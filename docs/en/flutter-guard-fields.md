English | [简体中文](../zh-CN/flutter-guard-fields.md) | [한국어](../ko/flutter-guard-fields.md)

# Flutter guard tables and reading rules

[Site lookup](flutter-guards.md) · [Columns and rules](flutter-guard-fields.md) · [Worked controls](flutter-guard-runs.md) · [Rethrows](flutter-rethrows.md) · [Constructor tests](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

Use [source unit keys](flutter-record-fields.md). A position like `u442:890C11` gives the unit, line and UTF-16 column. End positions are exclusive. Short endpoints reuse the current unit. A dash means absent or unresolved at this stage. Preserve all IDs within this edition only. Number gaps are expected because the same source order includes expressions outside the selected checks.

## At the check

| `sites.tsv` | Interpretation |
| --- | --- |
| `siteID` · `constructorSite` · `priorControl` | One `gx` per occurrence. Match earlier `gc`, `FC`, `FT` and `FH` keys exactly. |
| `owner` · `name` · `form` · `mobile` | Nearest recorded declaration. Snapshot IDs use the form in the [declarations](flutter-records.md). Other owners retain analyzer kind and position. `1` marks file membership only. |
| `site` · `stop` · `kind` · `node` · `type` | Source span, operation and AST node. Type belongs to the assertion condition or thrown expression. Rethrows have no new operand. |
| `scope` · `closures` · `localFunctions` | `assert` and `nested` distinguish an assertion from one inside another. For throws use `inside` or `other`. Count anonymous and named local functions crossed before reaching the owner. |
| `condition` · `message` · `inner` | Root condition, optional message location and controls attributed to their nearest assertion. An error in the message has its own gate. |
| `context` | Enclosing constructs outside in. Each mark gives a kind and point, with a condition, pattern, argument destination or catch type when available. `guard` points to an outer assertion. `closure` marks a possible change of execution time. |
| `previous` | Earlier statements in enclosing blocks. Keep prior assertions and single-exit conditional arms. Read `?` as a pair of then and else arms separated by `/`. `pass` means no single exit recorded. Loop exits and local returns need their own scope. |
| `localInputs` · `contextInputs` · `throwingTargets` | [Formal keys](flutter-input-paths.md) referenced by the operand or surrounding tests, then known targets inside the thrown expression. Trace earlier exits separately. A nested callback can capture a formal and run later. |

`2261` sites have earlier checks or simple exits recorded. `535` sites cross an anonymous function and `33` a local function. These sets overlap. A lexical path can cross loop iterations, deferred work, catches and earlier failures. Read the referenced code before treating any condition as necessary or sufficient.

## Nested decisions and operands

| Table | Interpretation |
| --- | --- |
| `nested.tsv` · `branchID` · `owner` · `kind` · `site` · `stop` | `4098` nested operations inside `1980` assertions. Include local calls, boolean arguments, returns and short circuits. `yieldBool` is an expression-bodied boolean result. |
| `expression` · `first` · `second` · `pattern` · `detail` · `target` | Test or inspected operand, arm or member positions, optional pattern or iteration source, associated type or switch location and resolved target. Local calls can point to a function name and arguments to a parameter name. |
| `assertions` · `closures` · `locals` · `function` | Nearest first, with a local function binding when resolved. Match the binding against `target` on `localCall`. Existence of an argument or branch cannot establish invocation. |
| `expressions.tsv` · `role` · `contexts` | `11190` unique source spans. Count `5811` root assertions first, `1723` further surrounding or earlier tests and `3656` other nested expressions. Reuse the same `cp` across links. |
| `shape` · `atoms` | `v1` is the first `ca` in order. Respect `not`, short-circuit `all` and `any`, `coalesce` and conditional `select`. Preserve deferred calls as units. A source position can recur in more than one enclosing expression. |
| `inputs` · `parameters` · `targets` · `local` | Formal input keys, other parameter positions, SDK targets and local bindings from identifier resolution. The sets can include nested bodies. A type name can be a reference too. |
| `record` · `call` · `external` · `unresolved` · `writes` | Sites of structural fields, function calls without an ordinary ID, other targets, unclassified identifiers and setter or update references. A write in a skipped closure need never occur. |
| `atoms.tsv` · `family` · `operator` | `11501` distinct comparison or operand spans. `lt`, `le`, `eq`, `ne`, `ge` and `gt` retain operand order. `value` can be a helper or a nonboolean receiver. `is` and `isNot` retain the type test. |
| `first` · `second` · `testedType` · `dispatch` | For each side read form, static type, constant or reference and span. `member` preserves a name only. Complex values require source evaluation. `dispatch` gives an SDK operator target when found. |

Grouping describes [Dart evaluation order](https://dart.dev/language/operators). The [numeric and nonnumeric cases](flutter-guard-runs.md) illustrate how to choose a control. Implicit casts, side effects, dispatch and asynchronous completion remain separate.
