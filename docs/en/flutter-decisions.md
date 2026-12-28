English | [简体中文](../zh-CN/flutter-decisions.md) | [한국어](../ko/flutter-decisions.md)

# Flutter declaration decisions

[Tables by source](flutter-records.md) · [Evidence columns](flutter-operation-fields.md) · [Worked cases](flutter-operation-cases.md) · [Earlier exclusions](flutter-use-gaps.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Of the 20,698 entries originally marked `unclassified`, 18,634 have a reference in a body directly, through a formal or through a possible base contract. The other 2,064 require a different check. Counts are for declarations. No number below measures live features, observed screens or distinct style properties.

1. Select a file in the [source index](flutter-records.md) and join its two tables by `id`. For instance, open [declarations](../evidence/flutter/3.50.4/declarations/material-13.tsv) and [operations](../evidence/flutter/3.50.4/operations/material-13.tsv) at `sdk26809`. The [chosen read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727) is in a build method. A [diagnostic read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055) is still reported in `allContexts`.
2. Read `role` for what to test, `contract` for the declared operation, `via` for how the use was found and `limit` for the next check. Inspect `conditions` and the [source bytes](../evidence/flutter/3.50.4/sources.tsv) before choosing an input. A conditional branch can skip the whole operation.
3. Carry the original reason and any additional roles from [the source record](flutter-record-fields.md). Then trace the actual part, time, value and receiver through the [model and renderer](flutter-traces.md). A matched operation leaves all runtime and visual results `unverified` here.

## Evidence route

| `via` | All | `unclassified` | Decision |
| --- | --- | --- | --- |
| `direct` | 18153 | 12526 | A body uses the declaration itself |
| `bound` | 10212 | 2680 | A body uses a formal or field reached through parameter binding |
| `base` | 3426 | 3424 | A body uses a base contract. Verify the receiver |
| `boundBase` | 30 | 4 | Binding first, then a candidate base contract |
| — | 15843 | 2064 | No such link. Consult `limit` and the other evidence sources |
| Σ | 47664 | 20698 | — |

[Redirecting factories](https://dart.dev/language/constructors#redirecting-factory-constructors) matter. Following only field and super formals left 2,268 of the 20,698 without a route. Matching 206 formals on 72 redirecting factories adds 203 `bound` and 1 `boundBase`. The last 2 entries, `sdk06089` and `sdk06091`, reach [assertions on length](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13). Check the separate [assertion and test records](flutter-operation-cases.md).

## First decision per declaration

Take the first matching row in this order, keeping other [review dimensions](flutter-roles.md) alongside it. This is a static choice of the question to resolve for each identity. In particular, `presentation` can include a registered input whose function is still disputed. Use the role together with its exact reference or the stated reason to keep it open.

| `role` | All | `unclassified` | Decision |
| --- | --- | --- | --- |
| `outOfRoots` | 201 | 136 | Outside selected imports. Exclude from mobile claims |
| `type` | 2329 | 0 | Type declaration. Inspect members and actual subtype |
| `construct` | 2123 | 0 | Constructor. Check selected path and arguments |
| `typeAlias` | 341 | 0 | Follow the target type, count spelling separately |
| `enumCase` | 910 | 0 | One finite variant. Find the selecting input |
| `constant` | 11782 | 0 | Other value in the original inventory. Check lookup or use |
| `contract` | 2434 | 2425 | Operation with a named contract below. Check its actual receiver |
| `readback` | 2966 | 2966 | Getter. Compare before and after the related operation |
| `emptyBody` | 106 | 106 | Empty method or function block. Look for overrides |
| `returnsWidget` | 170 | 170 | Returns `Widget`. Identify parent and inserted slot |
| `command` | 1486 | 1486 | `void` or `Future<void>` method or function. Check side effects and completion |
| `compute` | 3092 | 3092 | Other method or function. Inspect result, side effects and exceptions |
| `builder` | 280 | 148 | Widget builder. Bind supplied arguments and selected child |
| `callback` | 1668 | 988 | Other callable input. Confirm invocation and payload |
| `setter` | 404 | 311 | Other write. Confirm the write and subsequent read independently |
| `semanticsInput` | 678 | 435 | `semantics`. Compare accessible node and action |
| `resolvedStyle` | 407 | 90 | `stateValue`. Resolve with the actual state set |
| `composition` | 2040 | 1514 | `composition`. Follow child, key or render object |
| `stateInput` | 406 | 209 | `state`. Separate initial, controlled and restored values |
| `geometry` | 1980 | 857 | `geometry` or `geometry2`. Compare bounds and units |
| `presentation` | 5063 | 1515 | `appearance`, `paint` or `themes`. Check winning value and part |
| `environment` | 265 | 184 | `environment`. Vary one inherited input |
| `interaction` | 2053 | 1275 | `input`, `events`, `scroll` or `route`. Verify event order |
| `timing` | 668 | 427 | `time` or `temporal`. Compare fixed instants |
| `resource` | 140 | 82 | `resource` or `asset`. Check selected bytes and load outcome |
| `infrastructure` | 599 | 435 | `infrastructure`, `host`, `dependencies` or `runtime`. Require a consumer before claiming a screen effect |
| `boolean` | 1109 | 614 | `gate`. Check both values and omitted input. Include controlled booleans such as `Switch.value` |
| `openType` | 120 | 72 | `opaque`. Resolve missing, generic or dynamic type before use |
| `data` | 1844 | 1161 | `payload` or `modeldata`. Follow branch, format or content consumer |
| Σ | 47664 | 20698 | — |

## Selected operation contracts

Open the [504 exact roots](../evidence/flutter/3.50.4/contracts.tsv). A root names a method or setter with a specific responsibility. Include overrides only on the same side of the analyzer relation. The SDK column includes internal definitions as well as the reader subset. This positive list can grow. A missing contract leaves the corresponding effect open.

| `contract` | Roots | Reader | `unclassified` | SDK | What to inspect |
| --- | --- | --- | --- | --- | --- |
| `layout` | 61 | 347 | 347 | 603 | Inputs, dry estimates, baseline and assigned geometry |
| `paint` | 99 | 229 | 220 | 425 | Drawing commands, clip, paragraph, effect and layer order |
| `semantics` | 121 | 159 | 159 | 187 | Accessible tree, description, handler registration and delivery |
| `pointer` | 35 | 170 | 170 | 248 | Hit route, competing recognizers and accepted pointer |
| `key` | 15 | 31 | 31 | 58 | Focus, hardware key, action and shortcut |
| `edit` | 30 | 38 | 38 | 48 | Connection, selection, value edit and form validation |
| `scroll` | 17 | 26 | 26 | 44 | Constraints on scrolling, activity and position change |
| `route` | 43 | 60 | 60 | 65 | Route and overlay operations including pop results |
| `state` | 14 | 129 | 129 | 785 | Lifecycle, dependency change and state update |
| `time` | 17 | 17 | 17 | 17 | Animation and frame scheduling |
| `host` | 16 | 41 | 41 | 45 | Channel and resource requests and delivery |
| `build` | 13 | 694 | 694 | 1371 | Construction of widget subtrees, elements and render objects |
| `dirty` | 12 | 18 | 18 | 22 | Invalidation or scheduling. Wait for a later pass |
| `diagnostic` | 11 | 490 | 490 | 539 | Inspection and debug painting. Check normal behavior separately |
| Σ | 504 | 2449 | 2440 | 4457 | — |

The contract count includes 15 declarations outside the mobile imports. They keep `outOfRoots` as their first decision. Read `contractPath` for the override chain. [Layout](https://api.flutter.dev/flutter/rendering/RenderObject/performLayout.html), [paint](https://api.flutter.dev/flutter/rendering/RenderObject/paint.html) and [semantics](https://api.flutter.dev/flutter/rendering/RenderObject/describeSemanticsConfiguration.html) require different evidence. The SDK tables pin the declarations when live documentation changes.
