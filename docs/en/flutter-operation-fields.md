English | [简体中文](../zh-CN/flutter-operation-fields.md) | [한국어](../ko/flutter-operation-fields.md)

# Flutter operation evidence

[Decisions](flutter-decisions.md) · [Tables](flutter-records.md) · [Examples](flutter-operation-cases.md) · [Receiver checks](flutter-dispatch.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Read one [operation file](../evidence/flutter/3.50.4/operations/widgets-03.tsv) next to its [source records](../evidence/flutter/3.50.4/declarations/widgets-03.tsv). Match the first three columns and `inventory`. Preserve each reference as a separate fact, including facts from a different side of an accessor. A dash means the field has no match or does not apply in this scan.

## Rebuild the evidence

1. Use the [resolved scan](flutter-consumers.md) and [SDK library control](flutter-declarations.md). Mapping the native wrapper through the Dart SDK in memory gave the same 597,580 reference records in order and 10,142 override results. There were 877 informational diagnostics and 247 warnings in the 714 units. Of the warnings, 222 concern internal annotations and 25 concern documentation imports. This comparison reported zero errors. It did not build Flutter.
2. For the relevant forms, mark body, assertions and declarations separately. The source reader's 11,537 assertion matches include 1,593 type references on 186 IDs. Do not move them into body reads. Compare [override pairs](flutter-dispatch.md) by base element and side. Keep 9,115 unique pairs in scope.
3. Follow each parameter through an analyzer redirect, its super parameter or its initializing field. Match a named redirect by label and a positional one by ordinal. Keep all intermediate IDs. For a body reference, identify its enclosing declaration, the nearest expression use and its lexical conditions. Separately follow the receiver's inherited contract.
4. Prefer the declaration and bound targets before base candidates. Within that group prefer a use outside a diagnostic contract, fewer binding steps and a shorter base path. Prefer a use outside a nested closure, a callback call, a recognized phase, a phase beyond `build` or `dirty`, a store, write, operation or test, an argument, then a conditional site. Break ties by the text of the original source location, then scan order. A representative reference is enough for lookup. Replay requires checking other uses and earlier exits.

## Evidence columns

Use `sdk` IDs or [file locations](flutter-record-fields.md) throughout. `>` separates successive declarations. A location can be an internal target outside the 47,664.

| Column | Reading rule |
| --- | --- |
| `role` · `shape` | [First question](flutter-decisions.md) and analyzer declaration or body form. `field`, `super` and `explicit` describe formals. `empty` is an empty block. `declaration` can still have initializers. `abstract` and `external` require implementation lookup. |
| `flags` | Direct metadata `deprecated`, `protected` or `forTesting`, executable `static`, `unexposed` for missing export evidence and `registry` for any matched receiver. Flags overlap. |
| `contract` · `contractPath` | Declared or inherited [operation](../evidence/flutter/3.50.4/contracts.tsv) and shortest proof to its root. An override can return early or implement different behavior. |
| `bound` · `redirected` | All subsequent formal and field locations, even without a use. `1` indicates a factory redirect at the first step. |
| `limit` · `via` · `chain` | First limit below, selected route and path from the original ID to the declaration used at `site`. A base path requires an eligible receiver. |
| `consumer` · `site` · `use` | Enclosing declaration, use location and recorded operation. Check the source for the exact receiver, invocation, operator, update or construction. |
| `action` | `callValue` invokes a callable value. `operation` groups calls, operators and construction. Other actions distinguish `test`, `argument`, `store`, `write`, local `bind`, member or index `access`, `output` and remaining `read`. |
| `expression` · `point` · `destination` | Nearest recognized expression context and its position. The resolved destination can be an argument, assigned target or member accessed through this value. A missing target may be local, foreign or unresolved. |
| `transfer` | For a store or argument, `expression` marks a read without an intervening tracked transformation. `inside` marks another operation or a surrounding expression. Neither proves value equality. |

| Context | Reading rule |
| --- | --- |
| `closure` · `conditions` | Nested function expression and enclosing control expressions, nearest first. Each condition gives the test span as `kind@unit:lineCcolumn..lineCcolumn` with an exclusive end. The test may be the use itself. |
| `atPhase` · `phasePath` | Consumer's enclosing method and its contract chain. A closure declared while building may run long after that build. |
| `allContexts` | All recognized enclosing phases of direct and bound uses. Excludes speculative receiver matches. A base-only row can have `atPhase` but no direct context. |
| `outbound` · `sampleOut` | Contracts called or written from this declaration itself, including nested functions. One target and position separated by `@`. Inspect the target's own contract. |
| `outClosure` · `outConditions` | Closure and enclosing conditions of that outbound sample. A call elsewhere in the body does not prove dependence on any specific input. |

`test`, `then`, `else` and `case` refer to tests and branches. `yes` and `no` mark conditional expression arms. `switch` and `switchValue` identify the subject. `loop` and `do` retain loop tests. `lhs` and `rhs` refer to the two sides of `&&`, `||` and `??`. Check the left value before requiring the right. Recheck all earlier returns, loops, exception paths, lazy builders and asynchronous callbacks. The spans do not form complete path predicates.

## First reason to withhold a runtime claim

With a selected route, stop at the first applicable entry through `caller`. Without one, use `contract` through `noCaller` after the first two scope checks. Retain any other evidence in its own column.

| `limit` | All | `unclassified` | Decision |
| --- | --- | --- | --- |
| `outOfRoots` | 201 | 136 | Outside the selected mobile file set |
| `namespace` | 2670 | 0 | Type or alias declaration. Find a concrete use |
| `runtimeType` | 3434 | 3406 | Base reference. Match the actual receiver and side |
| `diagnostic` | 259 | 198 | Selected diagnostic use. Find an ordinary consumer |
| `closure` | 1088 | 575 | Check whether the closure runs and when |
| `condition` | 14624 | 7745 | Evaluate the controlling expression and selected branch |
| `formal` | 3917 | 972 | Check binding, omission and later override |
| `handler` | 173 | 171 | Check delivery, arguments, effects and cancellation |
| `write` | 435 | 350 | Find the resulting value and a later read |
| `destination` | 4753 | 3058 | Check the receiving expression and final value |
| `caller` | 3026 | 2069 | Select an entry point, capture inputs and actual result |
| `contract` | 20 | 19 | Check implementation and possible external invocations |
| `outside` | 1812 | 848 | An example or test bears a reference. Check its assertions |
| `assert` | 108 | 90 | Check assertion mode independently |
| `supplied` | 25 | 7 | Supplied or initialized. Find what consumes it |
| `definition` | 1014 | 1003 | Only a definition or body at this step. Find a caller |
| `noCaller` | 10105 | 51 | No preceding reason. Check external consumers and unused values |
| Σ | 47664 | 20698 | — |

The last four checks preserve the actual SDK references, including assertions and supplies at bound targets. See [additional caller sets](flutter-extra-callers.md) before excluding anything.
