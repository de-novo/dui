English | [简体中文](../zh-CN/flutter-route-scenarios.md) | [한국어](../ko/flutter-route-scenarios.md)

# Flutter route scenarios

These are proposed comparisons at the [discovery](flutter-routes.md) and [navigation](flutter-navigation.md) revisions. Keep the raw source inventory, archived graph and independent original stack snapshots. For each row save the declaration, request, conditions, affected navigator, ordered stack before and after, active frame, returned value, errors and fallback. Use the [host controls](flutter-host-scenarios.md). All runs remain unverified.

## Source and identity

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| N01 | Point `appRoot` at the Flutter package, its workspace parent and a different package. Include an explicit profile target. | Check dispatch and package identity before comparing counts. Distinguish an ineligible project from an empty scan. <a id="case-n01"></a> |
| N02 | Compare a fully resolved package graph, missing configuration, excluded file, missing generated file and syntax error. | Record the actual analyzer diagnostics and supported units. An inferred import match cannot substitute for resolved type evidence. <a id="case-n02"></a> |
| N03 | Use a project class named `MaterialApp`, an external wrapper, import prefix, hidden symbol and re-export. | Compare owner and library identity with the candidate list in both resolution modes. Keep false positives and missed declarations. <a id="case-n03"></a> |
| N04 | Omit `home`, set it to null, set it to a page, then combine with a route for `/`. | Separate a present argument from a usable page. Record invalid combinations and assertions separately. <a id="case-n04"></a> |
| N05 | Declare the same path and name on both arms of a collection condition. Put them first on different lines, then on one line. | Verify node IDs, outgoing edges, [candidate IDs](https://github.com/de-novo/dui/blob/3a188eb840edd3159299aa6eff0036d3184ee8a9/crates/dui/src/native_map/edges.rs#L267) and both conditions. Flag any first-ID collision or condition lost in grouping. <a id="case-n05"></a> |
| N06 | Add a second unused app root, shared widget, unreachable callback, spread, cycle and runtime-built collection. | Check roots separately. Require finite traversal, source locations, clear limitations and no claim that an indexed callback executed. <a id="case-n06"></a> |

## Address and transition

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| N07 | Use `/a/b` as a platform route with and without `/a`, then remove `/a/b`. Override the initial factory. | Compare surviving routes and back order. Confirm the missing-final fallback only for the default factory. <a id="case-n07"></a> |
| N08 | Use named keys `edit`, `/edit`, `/edit?q=1` and `/item/:id`. Request `/item/7` without a custom generator. | The map uses literal names. Flag a skipped relative key, stripped query or a spurious parameter match in the source graph. <a id="case-n08"></a> |
| N09 | Order `/item/:id` before `/item/new` in GoRouter and reverse them. Vary case, parameter constraints and repeated slashes. | Compare first successful runtime branch with exact-first static selection. Retain normalized and raw addresses. <a id="case-n09"></a> |
| N10 | Use a dynamic ID as a whole segment, inside a prefix, alone and through a helper. Supply duplicate names across roots. | Separate dynamic, unknown, ambiguous and unrecognized cases. Keep parameter values, encoding and owner separate from a matched pattern. <a id="case-n10"></a> |
| N11 | Start with two entries, then one. Repeat `go`, `push`, `pushReplacement` and `replace` with the same destination. | Compare surviving page keys, transition, state disposal and returned result. Include the empty-base replacement branch. <a id="case-n11"></a> |
| N12 | Send two asynchronous route requests. Complete the earlier parse last, then repeat after the earlier delegate has started. | Verify latest committed configuration, stale replies and actual side effects. A late callback alone is insufficient to establish current state. <a id="case-n12"></a> |
| N13 | Test an entry block, redirect cycle, chains of 4, 5 and 6 redirects, then an exit veto. | Compare the configured limit, error handler, retained stack and content. Keep rejected requests as attempts. <a id="case-n13"></a> |
| N14 | Change a stateful shell branch, return, reset that branch and display a dialog on the root or local navigator. | Check active index, mounted hidden pages, scroll position, [dialog ownership](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L1628), barrier and observer delivery by version. <a id="case-n14"></a> |

## Original and replay

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| N15 | Set `canPop` false then true. Repeat with a back request, direct removal, platform gesture cancellation and a modal result. | Observe handling, callbacks, disposal, returned value and focus. Keep physical gesture evidence outside the default path. <a id="case-n15"></a> |
| N16 | Mix page-backed and pageless routes. Change keys, remove a parent page and compare fresh, restored and reloaded runs. | Check stack ownership, associated overlays, restorable IDs, results and process-specific identity. Never infer restoration from a retained in-memory route. <a id="case-n16"></a> |
| N17 | Open [Compass](flutter-compass.md) via development and staging. Change only the synthetic authentication response and requested location. | Capture the initial request, redirect decisions and visible content. Separate a direct request from the result of completing login. <a id="case-n17"></a> |
| N18 | Follow search, results, activities and new booking through actual actions. Replay a prefilled itinerary and direct route requests separately. | Record pending, failure, retry and completion for each command. Require evidence of each action, state update and final page even if both runs end on the same image. <a id="case-n18"></a> |
| N19 | Request `/booking`, `/booking/0`, a missing numeric ID and a non-integer ID. | Compare parent and child effects, ID parsing, load and create outcomes, error actions and return stack. A path-pattern match cannot establish usable content. <a id="case-n19"></a> |
| N20 | Move a declaration to a new line, then rename it and change a branch while an older result is pending. | Reconcile source spans, endpoint lookup, versioned IDs and evidence. Reject stale frame substitution and report unresolved targets after edits. <a id="case-n20"></a> |
