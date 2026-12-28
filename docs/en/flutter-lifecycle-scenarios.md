English | [简体中文](../zh-CN/flutter-lifecycle-scenarios.md) | [한국어](../ko/flutter-lifecycle-scenarios.md)

# Flutter identity, lifecycle and restoration scenarios

These are proposed comparisons for [#2038](https://github.com/de-novo/dui/issues/2038) and [#2048](https://github.com/de-novo/dui/issues/2048). Execution and pixels are `unverified`. Use synthetic, distinct initial, edited, default and restored values. Record an occurrence ID, source, parent slot, observed key comparison, owner, frame, scope path and app lifetime at every checkpoint. Compare the same action with fresh state and retained state. Keep past evidence immutable.

## [Element identity](flutter-identity.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| U01 | `StatefulWidget` · `A → B → A` | Keep type, key and location. Edit before replacement. Check one initialization for a surviving element, old and new values at each update and resulting frames. |
| U02 | `Key('x')` · `ValueKey<String>('x')` · `ValueKey<Object>('x')` | Check equality of the first pair and runtime type difference with the last. Use a new `UniqueKey` as a remount control. |
| U03 | `ObjectKey` · `ValueKey` | Use distinct objects with equal values and a stable comparison. Compare identity, equality and retained edits after swapping. |
| U04 | `[A,B,C] → [C,A,B]` | Compare unkeyed siblings, stable keys and lazy builders with and without an index callback. Check state owner per row, surviving focus and disposal. |
| U05 | `GlobalKey` · `F → F` · `F → F+1` | Move a child between parents under different themes in the same frame, then repeat across finalization. Compare deactivation, activation, disposal, dependency and color. |
| U06 | `GlobalKey` × 2 | Attempt simultaneous ownership of one global key in two branches. Record the diagnostic phase and assertion mode. Keep identifier collision separate from missing content. |
| U07 | [`CupertinoDatePicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L782) · `time → date` | Compare the same key against a fresh key. Capture the mode assertion on the existing time state and the separately created date state. |
| U08 | `AutomaticKeepAliveClientMixin` · `true → false` | Move outside the cache extent, then back. Repeat after updating the keep request. Compare mounted lifetime, scroll value and stored row data separately. |

## [Updates and controllers](flutter-state-index.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| U09 | `InheritedWidget` · `dependOnInheritedWidgetOfExactType` · `getInheritedWidgetOfExactType` | Change one provider aspect while keeping children stable. Compare subscriber, read-only child, notification filter and a missing-provider control. |
| U10 | `ValueNotifier<List>` · `A → A → B` | Edit the same list and reassign it, then supply a fresh ordinary list. Count setter calls, notifications and builds before and after each pump. |
| U11 | `ValueListenableBuilder` · `A → B → dispose` | Notify both sources after replacement, then again after disposal. Only the active subscription can drive a new value. Check stale listeners without relying on pixels. |
| U12 | `FutureBuilder` · `A → B` | Complete the previous future last. Verify stale completion is ignored and compare a synchronous completion with a delayed one. Record waiting frames actually seen. |
| U13 | `StreamBuilder` · `data → error → done` | Repeat with replacement during a pending event. Check cancellation and retained values separately from the snapshots selected for display. |
| U14 | `TextField` · `external → local → external` | Start with selection and composing text. Verify the copied editing value, listener migration, disposal of the local object and independent focus ownership. |
| U15 | `TextFormField` · `initialValue A → edit B → initialValue C → reset` | Retain the key. Compare cached initial text, current field value, visible text and callback synchronously and on the next frame. Repeat with a new key. |
| U16 | `setState` · `dispose` | Schedule a delayed update, remove the subtree and finish the operation. Compare canceled work and a late update under assertions. Record whether the state is still mounted. |

## [Restoration](flutter-restoration.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| U17 | `restorationScopeId` × `restorationId` × `enabled` | Cross present and absent scopes, child IDs and platform restoration. Check root arrival, child bucket, registration and stored value. An initial restore callback can occur with no data. |
| U18 | `RestorableStringN` · `absent → null → '' → 'A'` | With a non-null default distinguish a missing key from a present null and from an empty string. Compare default creation, decoding and value initialization. |
| U19 | `bucket A/x` · `bucket B/x` | Use identical local IDs under different parents, then collide within the same parent through frame finalization. Record ownership and conflict diagnostics. |
| U20 | `A/x → A/y → B/y` | Retain the state while renaming and moving the bucket. Replace the root with another payload. Distinguish adoption, a fresh registration and a repeated restore. |
| U21 | `RestorableTextEditingController` · `A → B` | Use nonempty selection and composition. Capture submitted text separately. Compare restored text and lost ranges with an externally managed controller. |
| U22 | `DropdownMenuFormField` · `A/X, B/X → B/Y` | Select the later duplicate, persist and reorder. Repeat after changing locale. Compare first matching label, nullable match result, form value and visible text. |
| U23 | `RestorableDateTime` · `UTC → local` · `09:37` | Use a nonzero submillisecond component and change time zone. Decode time of day separately from epoch time. Verify the ordered payload `[37, 9]`. |
| U24 | `RestorableEnum` · `index → name` | Compare reordered enum entries with a removed name and incompatible stored type. Check assertion mode and default separately. |
| U25 | `keepScrollOffset` × `restorationId` × `PageStorageKey` | Scroll to a distinct offset and let motion finish. Recreate only the child, then recreate the tree. Compare page storage reads, registered offset and post-layout clamping. |
| U26 | `PageView` · `1.5` · `320 → 480` | Disable snapping, save the fractional page, then change viewport width. Compare page index, viewport fraction and reconstructed pixels. Repeat on independent axes in a two-dimensional view. |
| U27 | `Page A → push B → restorablePush C → Page D` | Compare against a fully restorable chain. Check interruption at an ordinary push, the new page boundary, parser inputs and reconnecting a registered route future. |
| U28 | `WidgetTester.restartAndRestore` · `restoreFrom` | Mutate a registered value and an unregistered process global. Compare data replay, a new root and a genuine new process. A surviving global cannot prove restoration. |

## [Lifecycle and reload](flutter-lifecycle.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| U29 | `∅ → P` · `D → P` · `P → P` | Compare target only, expanded path and no binding change. Collect raw message, emitted states, listener callbacks and frames separately. Repeat for all 30 matrix rows. |
| U30 | `R → P → R` | Expect `I → H → P` and `H → I → R`. Check `onRestart` and `onShow` on return. Record the scheduler gate separately from displayed frames. |
| U31 | `AppLifecycleListener` · `attach → dispose` | Attach after the first transition, change state, dispose, then repeat. Check no initial replay and no post-disposal callbacks. Observe exit requests independently. |
| U32 | `Android` · `focus true → false → true` | Keep activity resumed. Correlate window focus, emitted app state, editable focus, text selection, keyboard and route. Repeat across stop and resume. |
| U33 | `iOS` · `active → inactive → active` | Repeat with a real background transition. Compare scene, visible controller, lifecycle channel and restoration data. Do not infer process death from interruption. |
| U34 | `Image` · `PaginatedDataTable` · `reassemble` | In an existing reload trace distinguish a new provider resolution and cache updates from a remount. Confirm prior user edits and row ordering separately. |
| U35 | `initState` · `build` · `main` | Compare debug reload, hot restart and clean process start using distinct initialization markers. Record rejected reloads and retained globals. Compare model evidence only at a known frame. |
| U36 | `Android` · `iOS` · `cold → edit → restore` | In a separate authorized device run, verify engine options and OS payload delivery. Repeat with restoration disabled, a missing ID, no final callback and a clean install baseline. Keep missing device evidence unverified. |

At each checkpoint compare the [host record](flutter-observations.md), [model trace](flutter-traces.md), visible geometry, semantics and independent pixel evidence. Preserve unknown ownership and missing frames explicitly. A missing renderable concept and a missing reference capture have different outcomes. No scenario above changes the [default path](flutter-host.md).
