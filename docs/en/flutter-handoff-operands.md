English | [简体中文](../zh-CN/flutter-handoff-operands.md) | [한국어](../ko/flutter-handoff-operands.md)

# Flutter comparison coverage and other operands

[Value paths](flutter-handoffs.md) · [Match rules](flutter-handoff-fields.md) · [Absent links](flutter-handoff-limits.md) · [Further operands](flutter-handoff-operands.md) · [Follow a change](flutter-handoff-cases.md) · [Earlier counts](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

A boolean can pass through an argument, assignment or local initializer before any control statement. At [`hs01516`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L2214) a text height contributes to a local boolean. Preserve the null check and the comparison to the sentinel separately. Null skips the second comparison. Both null and the sentinel lead to no height override here.

## Read multiple roles at one location

The [`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) files count `43,713` roles on `38,475` distinct subject spans. `site` to `stop` locates the operation. `first` to `end` locates the subject within the operation or its real target. `type` records the resolved subject type when available. `13,919` rows also have an earlier [`expression`](flutter-branch-fields.md). `atom` points to an earlier comparison. `assertion` flags `7,996` rows inside assertions.

| `family` | `kind` | Rows | Count as an additional goal outside assertions |
| --- | --- | --- | --- |
| `compare` | `eq` · `ne` · `lt` · `gt` · `le` · `ge` | 19,846 | Yes. The subject is the entire comparison. |
| `logical` | `andRight` · `orRight` · `not` | 4,882 · 2,984 · 2,811 | Yes. Record whether short-circuiting skipped the right side. |
| `argument` | `boolArg` | 4,988 | Yes. Inspect the receiving formal independently. |
| `nullAware` | `spread` · `mapValue` · `cascade` · `cascadeRead` · `cascadeCall` | 12 · 12 · 9 · 10 · 8 | Yes. No corresponding `mapKey` or `cascadeIndex` occurrences in this scan. |
| `otherValue` | `nullRight` · `assignRight` | 5,856 · 460 | No. A fallback expression supplies a value after the null check. |
| `call` | `call` | 1,835 | No. These are function expression callees. The [invocation paths](flutter-handoff-fields.md) use identifier and receiver evidence separately. |

`formal` records a resolved target when available for a boolean argument or a function expression invocation. `refs` counts eligible references in the subject under the same owner, including nested expressions and excluding pattern-only references. `inputs` lists directly identified public formal positions once each. Nested operands can repeat references. A missing direct position can still have a path through storage.

## Reconcile the binary comparisons

The six operators have `18,984` distinct matches in [assertion and failure operands](flutter-guards.md) or [branch operands](flutter-branches.md). The extra `862` in [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv) close the difference to `19,846` for these binary expressions in the pinned units, excluding metadata and comments. This excludes operator implementations, implicit comparisons and [relational patterns](flutter-branch-open.md).

| Operator | All | Additional |
| --- | --- | --- |
| `eq` | 8,850 | 330 |
| `ne` | 7,186 | 320 |
| `lt` | 1,196 | 59 |
| `gt` | 1,111 | 106 |
| `le` | 568 | 12 |
| `ge` | 935 | 35 |

Read `first` and `second` columns together for type, expression form, value or binding, start and end. `dispatch` identifies the available operator target. Of the extra sites, `256` are other equality checks, `224` test null, `187` compare two nonconstant numeric operands, `1` uses a boolean constant and `194` have a single numeric threshold. Preserve the operand type when comparing zero with a sentinel.

## Independent number controls

Join [`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv) by `tag`. Read `relation` from the variable `side` toward `limit`. Align `samples` with `results` in order. `T` and `F` are numeric outcomes. `x` indicates an unavailable outward neighbor at infinity. Integer samples use the preceding, equal and following values. Floating point samples use the nearest representable neighbors and add both infinities, negative zero and `NaN`.

| Set | `int` | `double` | Outcomes | Adjacent | Absent |
| --- | --- | --- | --- | --- | --- |
| [Checks](flutter-guard-fields.md) | 529 | 754 | 6,848 | 2,547 | 17 |
| [Branches](flutter-branch-fields.md) | 708 | 1,005 | 9,135 | 3,402 | 24 |
| Further | 108 | 86 | 919 | 381 | 7 |
| Total | 1,345 | 1,845 | 16,902 | 6,330 | 48 |

There are `3,190` rows for `3,189` sites because `ca53208` has two domains. An independent Dart calculation matched the new `919` outcomes and `381` adjacent values. For example, [`hs00038`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/channel_buffers.dart#L570) yields `FTF` for `0,1,2`. Earlier guards on the input still apply. For `hs01516`, negative zero compares equal to zero while `NaN` does not. Test whether the calling API accepts each sample separately.
