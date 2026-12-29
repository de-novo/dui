English | [简体中文](../zh-CN/flutter-branches.md) | [한국어](../ko/flutter-branches.md)

# Flutter source decisions and their inputs

[Follow an input across calls](flutter-handoffs.md) and [compare the previous receiver](flutter-handoff-cases.md).

[Decisions](flutter-branches.md) · [Field guide](flutter-branch-fields.md) · [Selector values](flutter-switches.md) · [Finite cases](flutter-branch-finite.md) · [Other patterns](flutter-branch-open.md) · [Replay plan](flutter-branch-runs.md) · [Checks](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**Follow the value before naming a state.** In [`ListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975), a supplied alignment can skip both theme fallback reads. Force `titleHeight` and the tile height still changes the selected rule. A selected rule does not establish any painted position.

1. Find a full [formal key](flutter-input-paths.md) such as `sdk22468.36` in [the input table](../evidence/flutter/3.50.4/branches/inputs.tsv). `titleAlignment` has no direct mention here. The linked field `sdk22541` occurs in [`cb17160`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975) and [`cb17161`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975).
2. Read the two `orNull` spans from the inside out. Only when the widget and tile theme both omit the value can [`cb17162`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L977) choose by `useMaterial3`. Trace the resulting alignment to [`cb17071`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L137). For `titleHeight` the test at [`cb17074`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L153) is strictly above `72.0`.
3. Compare the three candidate inputs independently. Keep the assertion on `isThreeLine` and `subtitle` at [`cb17080`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L430) as a separate prerequisite. Record the actual height after layout and the child offsets in a [replay](flutter-branch-runs.md).

## Where to look

| Table | Rows | Files | Use |
| --- | --- | --- | --- |
| `controls` | 56,240 | [`01`](../evidence/flutter/3.50.4/branches/controls-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/controls-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/controls-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/controls-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/controls-05.tsv) · [`06`](../evidence/flutter/3.50.4/branches/controls-06.tsv) | Start at `cb` by declaration or location. |
| `expressions` | 45,231 | [`01`](../evidence/flutter/3.50.4/branches/expressions-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/expressions-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/expressions-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/expressions-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/expressions-05.tsv) | Additional `cp` spans beyond [checks](flutter-guard-fields.md). |
| `atoms` | 44,953 | [`01`](../evidence/flutter/3.50.4/branches/atoms-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/atoms-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/atoms-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/atoms-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/atoms-05.tsv) | Additional `ca` operands and comparisons. |
| `inputs` | 24,194 | [`inputs.tsv`](../evidence/flutter/3.50.4/branches/inputs.tsv) | Direct matches and candidates via a [field](flutter-widget-roles.md). |
| `numbers` | 1,713 | [`numbers.tsv`](../evidence/flutter/3.50.4/branches/numbers.tsv) | Additional scalar controls. |
| `selectors` | 1,301 | [`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) | All `switch` and pattern `if` subjects. |
| `arms` | 4,482 | [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) | Patterns, guard and body order. |
| `choices` | 4,091 | [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) | [Candidate paths](flutter-switches.md) for finite domains. |
| `variants` | 362 | [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) | Constants outside the [original table](flutter-input-defaults.md). |
| `relations` | 27 | [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv) | Relational patterns in source order. |

## What changed in the count

All `21,755` earlier decisions match by enclosing declaration, position, kind and subject text with multiplicity. They consist of `12,573` ordinary `if` statements, `3,326` conditional expressions and `5,856` instances of `??`. The extended register adds `34,485` occurrences. It counts operands, arms, nested tests and local calls separately. Do not multiply these counts to estimate screens, transitions or coverage.

The register covers `12,075` declarations in `618` of the `714` pinned units. Of these declarations, `5,813` have a public source ID. The [mobile file filter](flutter-mobile-scope.md) keeps `56,110` occurrences in `610` units, including `21,710` from the earlier set. Keep `130` outside the filter for reconciliation only. File inclusion cannot establish which operating system executes a branch.

Use [Dart branch semantics](https://dart.dev/language/branches) and [operator order](https://dart.dev/language/operators) at the pinned source. The [field guide](flutter-branch-fields.md) lists the recognized syntax and exclusions. These are static findings. No builds, app code or target tests ran. All concrete outcomes remain `unverified`.
