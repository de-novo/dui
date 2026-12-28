English | [简体中文](../zh-CN/flutter-handoff-fields.md) | [한국어](../ko/flutter-handoff-fields.md)

# Flutter input path selection and column guide

[Value paths](flutter-handoffs.md) · [Match rules](flutter-handoff-fields.md) · [Absent links](flutter-handoff-limits.md) · [Further operands](flutter-handoff-operands.md) · [Follow a change](flutter-handoff-cases.md) · [Earlier counts](flutter-branches.md)

[dui `c8d874202`](https://github.com/de-novo/dui/tree/c8d8742029a3e725b011ef2ae60d468f2e1b4ff9) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Use [the shared tables](flutter-handoffs.md) with the [source keys](flutter-record-fields.md). `sdk` identifies a public declaration. Its dot suffix selects a formal in declaration order starting at `1`. `u` selects a source location, `nu` a further binding at a name token. A dash means no entry. Check the unit before comparing line and UTF-16 column. End positions are exclusive.

## Four questions per input

| `inputs` | Question | Rule |
| --- | --- | --- |
| `grade` · `goal` · `path` | Which condition or operand mentions a candidate? | Start in the narrowest available class. `cb` refers to [earlier controls](flutter-branches.md), `hs` to [additional operands](flutter-handoff-operands.md). |
| `earlier` · `earlierGoal` · `earlierPath` | Can the same search reach a previous `cb`? | `strictPrior` permits the `scope` rules. `prior` also permits the `symbol` rules. A boolean argument may occur before the internal test. |
| `invocation` · `invokePath` | Can a function-valued reference be called here? | `localCall` permits the `scope` rules and `call` the `symbol` rules. A handler need never run. A return value needs a separate trace. |
| `use` · `action` · `usePath` | Where is the value used even without a condition? | Prefer `use` in mobile bodies, then `aux` for helper names, `guard` for assertions and `other` for excluded units. The endpoint can be another argument. |
| `widget` · `oldMobile` · `reads` · `links` | How much direct evidence is available? | Membership, previous mobile count, eligible identifier occurrences and outgoing transfer links from the formal itself. Bound storage can exist with zero reads. |

## Which steps qualify

Each route ends in an `hr` use after zero or more `hv` steps. In `steps` join `source` to the preceding `target`. In `uses` the last `source` must still match. Match `goal` to a member of `tests`. One reference inside a nested expression can be associated with several tests. `owner` identifies the enclosing declaration. `site` points to the reference or binding, `exit` to the receiving argument, statement or return. A bare exit position uses the same file.

| Filter | Include | Limit |
| --- | --- | --- |
| `plain` | Use formal references, final locals and final fields. Allow constructor bindings, field initializers, final local assignments and constructor arguments. No delayed function boundary or operation on the chosen transfers. | A formal can be reassigned. |
| `scope` | Also allow non-final fields, nested functions, selection, null fallback, explicit cast and null assertion. | Order and guard success remain open. |
| `symbol` | Use resolved reference identity across other receivers, stores, assignments, ordinary calls and returns. | Different calls may share a formal. |
| `computed` | Allow expression dependencies such as arithmetic or collection construction. | Measure the transformed value again. |
| `helper` · `outside` | First add helper owners. Then allow the rest of the `714` units. | Keep separate from ordinary mobile routes. |

The two narrowest classes accept lexical parameters and locals. Fields must be read on implicit or explicit `this` with matching declaring type, or through the current [`State.widget`](flutter-widget-state.md) whose resolved receiver type names that owner. `previous` marks the first `didUpdateWidget` argument. `base` is the declaring type and `context` is the surrounding class. Check `receiverType` against the actual instance. `simpleRead` checks just the step's source reference.

`mobile` selects `699` units. `deferred` flags crossing a nested function scope, including closures that could run immediately. `phase` uses lexical assertion containment and a name filter. `compare` covers `hashCode`, `==` and `compareTo`. `copy` covers `copyWith`, `copyWithDefaults`, `merge`, `applyDefaults`, `lerp`, `lerpFrom` and `clone`. `debug` covers prefixes `debug`, `_debug`, `toString`, `describeForError` and exact `toDiagnosticsNode`. Names alone cannot decide build mode or reachability.

## What the transfer preserves

| `form` | Links | Interpretation of `action` and `operations` |
| --- | --- | --- |
| `bound` | 14,712 | `11,373` field bindings, `3,127` super parameters and `212` redirects. Exclude `26` extension type representation bindings outside this formal index. |
| `plain` | 57,442 | Simple transfer with no marked intervening operation. Check assignment order separately. |
| `selected` | 13,750 | A conditional arm, switch result, null-aware access or fallback selects a value. Inspect the other arms. |
| `returned` | 8,961 | A named method or function result is used. Do not substitute a reference to the callable itself. |
| `checked` | 2,818 | A cast or null assertion may fail before delivery. |
| `computed` | 25,190 | Any further marked operation gives a dependency. A comparison, arithmetic or a container can change the result type. |

These are all `122,873` candidate links over a declaration set including `38,200` public and internal formals. `steps` retains the `20,152` used in the published routes. `uses` retains `20,650` distinct chosen endpoints, all `1,496` direct function-value call candidates and all `429` previous-receiver reads, with overlaps. `receiverSite` and `receiverID` locate the expression and its binding when available. `role` marks access kind. `outcome` describes the exit. `kept` and `changed` permit steps, `site` has no transfer action, other outcomes identify exclusions such as `tear` for a method passed as a value.

## Argument identity

Three resolved views of the [same SDK units and overlay](flutter-decisions.md) agree on `243,747` reference locations and roles across the receiver and transfer scans. Each pass reported `0` errors, `247` warnings and `877` informational diagnostics. Exclude `106` references outside an indexed owner and `113` kind mismatches including `66` generated enum fields and `47` extension type references. Match the remaining `243,528` to declarations before searching.

Of `179,715` argument positions, skip `1,017` metadata arguments. For `178,698` others, `163,891` match an indexed formal directly, `728` match local positions, `10,386` refer outside the available set and `3,693` need the following distinctions. In [`arguments.tsv`](../evidence/flutter/3.50.4/handoffs/arguments.tsv), match `callable` to `base` and `ordinal` to the formal slot. `supplied` is the actual position among `total` arguments, so named `label` order can differ.

| `binding` | Cases | Treatment |
| --- | --- | --- |
| `ownerBase` | 1,567 | Recover the formal owner through the base element and verify the resolved callable's slot. |
| `unmatched` | 102 | `99` function expressions and `3` method calls without a matched slot. |
| `noSite` | 2,005 | The formal lacks a stable name location. |
| `noFormal` | 2 | The [engine entry](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L426) calls a function without a resolved slot. Check [the other invocation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L432) separately. |
| `enum` | 16 | Keep enum constant arguments outside the ordinary call rule. |
| `selected` | 1 | Resolve the [role choice](flutter-handoff-cases.md) before attributing the argument. |

## Representative choice and cross-check

For each class start at eligible references, preferring earlier control coverage, then fewer function boundaries and source order per endpoint symbol. Traverse backwards, minimizing computed links, total links, supplementary tests, deferred crossings, selections or checks, then assignments and stores. Break remaining ties by source and stable identifiers. Re-reading `56,920` routes confirmed every join. A separate reachability calculation agreed on membership in all six condition classes and both invocation classes. These are distinct checks on one source snapshot. No branch was executed.
