English | [简体中文](../zh-CN/flutter-branch-fields.md) | [한국어](../ko/flutter-branch-fields.md)

# Flutter branch tables and matching rules

[Decisions](flutter-branches.md) · [Field guide](flutter-branch-fields.md) · [Selector values](flutter-switches.md) · [Finite cases](flutter-branch-finite.md) · [Other patterns](flutter-branch-open.md) · [Replay plan](flutter-branch-runs.md) · [Checks](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use the [table links](flutter-branches.md) in numerical file order. Each numbered file has at most `10,000` rows of data. Join on keys across files. The ranges for additional `cp` and `ca` rows skip keys already in [the guard tables](flutter-guard-fields.md). A dash means no entry. Source columns use UTF-16 positions starting at 1 and exclusive ends in the [pinned units](flutter-record-fields.md).

## Controls

| `kind` | Count in the full source set | Interpretation |
| --- | --- | --- |
| `if` · `ifElement` · `select` | 12,573 · 542 · 3,326 | Statement, collection element, conditional expression. Read [patterns](flutter-switches.md) before treating a subject as boolean. |
| `switch` · `switchValue` | 602 · 651 | Statement and expression. |
| `case` · `default` · `valueCase` · `when` | 2,477 · 38 · 1,919 · 5 | Statement labels, expression arms, and separate conditions on pattern `if`. A switch guard belongs to its arm. |
| `and` · `or` · `orNull` · `setNull` | 4,882 · 2,984 · 5,856 · 460 | Left operand. Visit the right on true, false, null or null respectively. Only the last can assign through the left. |
| `propertyIf` · `methodIf` · `indexIf` · `elementIf` | 2,391 · 1,820 · 9 · 70 | Explicit null-aware receivers, then null-aware collection elements. Respect [collection semantics](https://dart.dev/language/collections). |
| `unwrap` · `cast` · `is` · `isNot` | 6,836 · 1,275 · 979 · 141 | Postfix null assertion, explicit cast and positive or negative type test. The first two may fail. |
| `for` · `forElement` · `while` · `do` · `catch` | 878 · 87 · 378 · 3 · 130 | Loop, collection loop and handler locations. An iteration source can take the place of a condition. |
| `returnBool` · `yieldBool` · `argBool` · `localCall` | 3,135 · 1,292 · 49 · 452 | Boolean returns, boolean expression bodies, boolean arguments within assertions and direct invocations of local functions. `yieldBool` denotes an arrow body. |

Read the first `15` columns like [nested controls](flutter-guard-fields.md). All `4,098` earlier rows are repeated with the same keys and values. `mobile` uses source membership. `legacy` marks the earlier three syntax families. `depth` counts `enclosing` pairs, each with a `cb` and a role, innermost first. All `61,442` pairs have verified source containment. `fields` lists matching receiver IDs in the recorded operand.

Only designated parent forms are recorded. `test`, `left`, `right`, `selector`, `arm` and `match` identify syntax positions. A path through `then`, `else`, `yes`, `no`, `value`, `body`, `loop` or `handler` can still cross a deferred closure. `receiver` and `invoke` separate evaluating a receiver from entering a call. Check the source for cascades, collection spreads, map entries, implicit operations, short-circuit tails, unrelated boolean arguments, side effects and exceptional exits. This register does not enumerate every expression or reconstruct a control-flow graph.

## Look up a position in the input table

| Columns | Meaning |
| --- | --- |
| `input` · `widget` | The full [formal key](flutter-input-paths.md). The flag covers `7,526` widget and companion positions. |
| `mentions` · `branches` · `first` | Distinct identifier sites, distinct operands containing that formal, then the first matching control by ID. Search all `inputs` cells in both expression tables and join `expression` to controls. |
| `fields` · `matched` · `receiverSites` | Number of linked fields, matching IDs and number of distinct matching sites in operands. Join each `matched` ID to `fields` in the control rows. Confirm the receiver instance and intervening writes independently. |
| `via` · `firstVia` · `overlap` | Number of controls via any linked field, first candidate and intersection with direct controls. No field search outside the flagged set. |
| `mobile` · `assertSites` | Count the union of direct and field candidates once in mobile units and separately inside assertions. The two subsets may intersect. |

## Input coverage by route

| Direct | Via field | Widget and companion inputs | Other formals |
| --- | --- | --- | --- |
| 1 | 1 | 382 | — |
| 1 | 0 | 285 | — |
| 0 | 1 | 3,638 | — |
| 0 | 0 | 3,221 | — |
| 1 | — | — | 4,879 |
| 0 | — | — | 11,789 |

Of `24,194` formals, `5,546` have `11,475` distinct identifier sites, or `13,652` links to controls after nesting. Of `4,365` field IDs, `2,148` have `5,056` distinct sites. Their `6,477` control links expand to `43,800` input and control pairs. Only two pairs repeat a direct link, `sdk38777.1` with [`cb42339`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7594) and `sdk38945.1` with [`cb42341`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8136). A child key can be read on another object. Identity of a field alone cannot prove value flow.

There are `9,184` positions with a candidate, `9,171` after the mobile filter. The widget subset falls from `4,305` to `4,304` by removing `sdk43153.3`. Keep `3,221` widget positions without a match. They can affect unconditional output or code beyond the recorded operands.

## Expression checks

Join `50,610` inspected operands to the earlier `11,190` spans with `5,379` shared. The union has `56,421` expressions and `56,454` distinct atoms. Follow `controls.expression` in both directions. The earlier `contexts` column omits `1,411` incoming links from outside nested checks. Across the union, `95,477` distinct identifier sites include `135` structural fields and `25` function references without an ordinary target. Dynamic `index` lookups at [`cb05900`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L30) and [`cb05902`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L37) remain unresolved.

For `1,712` additional thresholds, use `atom` and `domain` together. `ca53208` has both `int` and `double` controls. Read [sample order](flutter-guard-runs.md) with `708` integer rows and `1,005` double rows. Dart independently reproduced `9,135` comparison results and `3,402` adjacent pairs. `24` outward neighbors do not exist. For `27` relational patterns the same check used `arm` with `189` results and `54` adjacent pairs. Restore earlier arms, guards and valid ranges before predicting which comparison is reached.
