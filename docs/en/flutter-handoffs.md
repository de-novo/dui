English | [简体中文](../zh-CN/flutter-handoffs.md) | [한국어](../ko/flutter-handoffs.md)

# Flutter values across calls and receivers

[Value paths](flutter-handoffs.md) · [Match rules](flutter-handoff-fields.md) · [Absent links](flutter-handoff-limits.md) · [Further operands](flutter-handoff-operands.md) · [Follow a change](flutter-handoff-cases.md) · [Earlier counts](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**A missing branch match does not mean an unused input.** Start with [`Switch.onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109). The public widget passes its callback to another widget. That receiver reads it when checking whether to allow a change. Separately, an event can cause a call. The parent decides whether the requested value becomes the next input.

1. Find `sdk26086.3` in `inputs-02`. The earlier [direct and first-field search](flutter-branch-fields.md) reports `0` mobile matches. Read `path` as ordered steps ending in a use.
2. Follow `hv057781` to `sdk26146`. At [the internal call](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638), `hv057868` binds that field to `u330:683C5`. Then `hv057902` stores it in `u330:714C29`. Check the owner for every step.
3. `hr104782` points to [`cb22984`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786), a check on the current widget. `invokePath` ends at `hr104883` on [a drag path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L887). The [ordinary change handler](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L902) is another possible use. A representative route cannot prove which event ran.

## Shared tables

| Table | Rows | Files | Use |
| --- | --- | --- | --- |
| `inputs` | 24,194 | [`01`](../evidence/flutter/3.50.4/handoffs/inputs-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/inputs-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/inputs-03.tsv) | One row for every [published formal](flutter-input-paths.md). |
| `steps` | 20,152 | [`01`](../evidence/flutter/3.50.4/handoffs/steps-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/steps-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/steps-03.tsv) | Distinct `hv` links in the selected routes. |
| `uses` | 21,903 | [`01`](../evidence/flutter/3.50.4/handoffs/uses-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/uses-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/uses-03.tsv) | Route endpoints, invocation sites and prior receivers by `hr`. |
| `operands` | 43,713 | [`01`](../evidence/flutter/3.50.4/handoffs/operands-01.tsv) · [`02`](../evidence/flutter/3.50.4/handoffs/operands-02.tsv) · [`03`](../evidence/flutter/3.50.4/handoffs/operands-03.tsv) · [`04`](../evidence/flutter/3.50.4/handoffs/operands-04.tsv) · [`05`](../evidence/flutter/3.50.4/handoffs/operands-05.tsv) | Supplementary tests and operands by `hs`. |
| `arguments` | 3,693 | [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv) | [Binding exceptions](flutter-handoff-fields.md) with exact positions. |
| `semantics` | 34 | [`semantics.tsv`](../evidence/flutter/3.50.4/handoffs/semantics.tsv) | Role-specific check selected by [`cb37586`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L164). |
| `comparisons` | 862 | [`comparisons.tsv`](../evidence/flutter/3.50.4/handoffs/comparisons.tsv) | Binary comparisons outside the earlier atom set. |
| `numbers` | 194 | [`numbers.tsv`](../evidence/flutter/3.50.4/handoffs/numbers.tsv) | [More thresholds](flutter-handoff-operands.md). |

## First route under successively broader rules

Count each position once. The widget column includes the seven [companion owners](flutter-widget-roles.md). The last column is the subset of that column with no earlier mobile match. Read [the matching rules](flutter-handoff-fields.md) before using the counts.

| `grade` | All | Widget | No previous mobile match | Why this row |
| --- | --- | --- | --- | --- |
| `plain` | 8,458 | 4,242 | 1,371 | Narrow receiver rules and no transform on the selected links. |
| `scope` | 1,602 | 932 | 651 | Admit guarded transfers, deferred references or non-final fields with the same receiver checks. |
| `symbol` | 5,304 | 1,821 | 733 | Also allow other receivers, calls, returns and assignments. |
| `computed` | 352 | 25 | 18 | A derived value is needed. |
| `helper` | 2,628 | 85 | 58 | Include comparison, copying or diagnostic helpers. |
| `outside` | 48 | 4 | 4 | A unit outside the mobile set is needed. |
| `none` | 5,802 | 417 | 387 | [No qualifying conditional or operand route](flutter-handoff-limits.md). |
| Total | 24,194 | 7,526 | 3,222 | The earlier `3,221` unmatched widget inputs plus one match outside mobile. |

For `2,755` further widget positions a route exists before admitting computed values or helpers. Treat `1,371` of them as first inspection targets. A field can be read on another instance, a callback can remain uninvoked and an earlier guard can block the route. No row proves a product capability, host observation or frame change.
