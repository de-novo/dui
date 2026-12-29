English | [简体中文](../zh-CN/android-view-calls.md) | [한국어](../ko/android-view-calls.md)

# Android Views · calls after inflation

[SDK](android-sdk.md) · [XML](android-attribute-owners.md) · [View trials](android-views.md) · [Hosts](android-host.md) · [Library calls](android-library-ui-calls.md)

First compare `setTextSize` on rows 2715, 3539 and 3540 of [`members.tsv`](../evidence/android/view-calls/members.tsv). Start with the resolved XML value. Record each call on the actual receiver in order, including the JVM descriptor. The same input name can mean pixels, scaled units or an ignored request. The following checks describe SDK declarations and selected source branches. All screen outcomes remain unverified.

2026-12-29 · [dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [Google `37.2-r2` · `37.2-r1`](../evidence/android/entry/archives.tsv) · [`files.tsv`](../evidence/android/view-calls/files.tsv) · [`dui.tsv`](../evidence/android/view-calls/dui.tsv)

## Compare the first difference

Pin the build, target and runtime API, density, text scaling, theme, parent, focus and clock. Compare a fresh launch, a programmatic write and the equivalent user action. Undo it, recreate and repeat under a theme change and a text-size change separately. Keep event delivery, resolved value, model, layout, each renderer, independent reference and regression result separate. Source lines below use the pinned Java archive under `src/android/`.

| Declarations and source lines | First comparison |
| --- | --- |
| [`TextView`](https://developer.android.com/reference/android/widget/TextView#setTextSize%28float%29) 4708–4728 · [`NumberPicker`](https://developer.android.com/reference/android/widget/NumberPicker#setTextSize%28float%29) 1753–1757 · `Paint` 1952–1953 | Use 16 in both controls. The text view takes `sp` for one argument and an explicit unit for two. Active auto-size bypasses this manual sizing branch. The picker requires a positive value by annotation and forwards pixels to the wheel and editor. Check both baselines after scaling. Leave the native paint result open. |
| `TextView` 5042–5045, 6529–6538, 6564–6574 · 3478–3479, 3495 | Compare `setLineHeight` in pixels and with an explicit unit at 0 and above. Keep a negative value as a rejected-input trial. At API 35 compare `setMinimumFontMetrics` with an object and `null`. Check the next measure and last line. A stored reference alone cannot establish a redraw. |
| `TextView` 7248–7251, 7611–7616, 12345–12347, 12398 · 3511–3512 | Compare a string resource ID and literal digits. `setText(int)` resolves a resource. `setSingleLine()` invokes the true branch. Switch back explicitly after inserting a newline. Check transformed text, cursor and height with the editor focused. |
| `EditText` 191–202 · `AbsSpinner` 281–295 · 2270–2271, 1881–1882 | `setSelection(1)` selects a text offset or an adapter position. Change the text or remove a row, then inspect the selection and focus after layout. For the animated variant compare targets just inside and outside the currently visible children. |
| `ExpandableListView` 564–568, 600–612 · 2305–2307 | `setAdapter(ListAdapter)` throws. `setAdapter(ExpandableListAdapter)` sets up a connector when given an adapter. Check empty, populated, expanded and detached states and the next group click. A bridge with the same name is insufficient to select the overload. |
| [`TimePicker`](https://developer.android.com/reference/android/widget/TimePicker#setHour%28int%29) 183–185, 204–206 · 3566, 3568 | Hours 0–23 and minutes 0–59. The source constrains both before the delegate. Check each endpoint and one step outside where callable. Switch presentation, then compare displayed time and callback values. |
| `ProgressBar` 1729–1768 · `ViewFlipper` 105–108, 173–193 | Write progress above the maximum before and after leaving indeterminate mode. The first write can be ignored and the later one bounded. For a flipper, hold the interval fixed and change visibility while started. Compare logical child and sampled frame separately. |
| [`View`](https://developer.android.com/develop/ui/views/layout/custom-views/custom-drawing) 21454–21464, 21754, 26350, 29019, 29083 | Compare changing `width` alone and calling `setLayoutParams`. Passing `null` throws. The assignment resolves direction, notifies a parent group if present and requests layout. Check `onMeasure`, `onLayout`, `onSizeChanged` and `onDraw` independently. A paint invalidation need not change geometry. |

## Read the declarations

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`public`](../evidence/android/sdk/members.tsv) · [`members.tsv`](../evidence/android/view-calls/members.tsv) · [`parameters.tsv`](../evidence/android/view-calls/parameters.tsv) · [`versions.tsv`](../evidence/android/view-calls/versions.tsv)

Use the 1-based file line including the header as `memberRow`. `publicRow` points to the original inventory. Within the 83 view and 16 parameter types the SDK has 3,778 public and 517 protected positions. Keep protected hooks for subclasses separate from public app calls. Four class initializers and two package constructors are outside both sets. The latter belong to `InlineContentView` and `SplashScreenView`. Neither has a public constructor here.

| Match | Count | How to reproduce |
| --- | --- | --- |
| `literal` | 4247 | Use binary owner, name and descriptor from `android.jar`. Compare parameter and result spellings without generic arguments in `android-stubs-src.jar`. For a nested class open the outer Java file. `stubLine` starts at 1. No stub was executed. |
| `generic` | 6 | Keep `T` from the stub. Each owner and name has one source candidate. Retain the compiled descriptor alongside it. This does not resolve the project’s type argument. |
| `result` · `adapter` | 36 + 6 | Keep synthetic bridges separately. `nearRows` names candidates in this table with the same owner, name and parameter types or, only for `setAdapter`, the same arity. Verify the called descriptor. No second action or inferred dispatch. |
| `parameters.tsv` | 3787 | Read `slot` from 0 for each source declaration. There are 464 parameter and 168 declaration nullability marks. Preserve recent marks separately. A missing mark gives no null policy. |
| `versions.tsv` | 4302 | Read `data/api-versions.xml` by class and field or full method descriptor. Of 4,295 positions, 3,239 have local metadata. For 1,056 others follow declared parents and interfaces. The 7 dual matches are `requestLayout`. Keep both. In 218 ancestor rows the receiver class is newer than the referenced member. No local override date follows from this. |

Preserve `36.1`, `37.0`, `37.1` and `37.2` as published. Keep class and member levels, deprecation in the class file and dated deprecation separate. Of 4,253 source declarations, 652 share an owner and name with another declaration in 220 groups. Keep constructor and parameter order intact.

## Value constraints and XML clues

[`annotations.tsv`](../evidence/android/view-calls/annotations.tsv) · [`symbols.tsv`](../evidence/android/view-calls/symbols.tsv) · [`paths.tsv`](../evidence/android/model/views/paths.tsv) · [`uses.tsv`](../evidence/android/attribute-owners/uses.tsv)

In `data/annotations.zip` read `item` from 1 inside each package XML. 428 items contain 432 annotations. There are 2 class annotations and 430 attached to 412 member rows, including the protected cases. Preserve `CallSuper`, threading, units, resource types, sizes and open endpoints. A declared range alone gives no clamping behavior. No package XML here covers `GLSurfaceView` or `InlineContentView`.

The 124 `IntDef` records include 528 references to 291 integer fields. Resolve each `fields` ID in `symbols.tsv` using its signed value and declaring binary. Preserve individual choices and explicit `flag=true` combinations. Both `getFitInsetsTypes` and `setFitInsetsTypes` have empty lists here. Do not infer that only 0 is allowed.

Of 926 public and 13 protected setter spellings, exclude 6 bridges and 3 static host methods. Among 930 instance declarations, 3 take no arguments and 89 take more than one. A lowercase first letter after `set` gives 407 spelling matches to public XML names. Only 246 have attribute paths. The other 161 lack one. Of 523 without such a spelling, `setMinimumFontMetrics` has a method path and 522 have neither clue here. Preserve owner and overload before deciding whether a property can represent the call.

## Choose a trial

These 26 starting points use the receiver, name and kind. A getter can have side effects and a setter can be ignored. Inspect actual dispatch before assigning a model role. Embedded surfaces stop at the Android boundary.

| `trial` | Rows | What to compare on screen |
| --- | --- | --- |
| `construct` | 295 | Inflate in two differently themed parents. Compare a default style attribute, a fallback style resource and an explicit value, then rebind. |
| `params` | 128 | Reuse a child under a different parent. Compare copying parameters, mutating a field and reassigning the object. Inspect the next measure pass. |
| `window` | 98 | Change only the inset mask or window field. Inspect the applied window configuration, clipping and usable tap area after relayout. |
| `children` | 78 | Insert, reorder and remove a child. Record parent identity, drawing order, overlap, focus and hit receiver before and after reattachment. |
| `geometry` | 280 | Hold the content constant and change a bound by one pixel. Record measure constraints, reported size, baseline and final frame independently. |
| `paint` | 137 | Replace one drawable state. Distinguish a dirty region, a draw callback and the actual composited pixels. Compare parent and child clips. |
| `text` | 128 | Alternate resource and literal text. Pin the face, direction and available width. Compare spans, baselines, wrapping and selection after resizing. |
| `style` | 138 | Reverse two writes to the same visual region. Compare the effective tint, transform, alpha and clipping after a state change. |
| `write` | 227 | Set a value, set it again, restore the prior value. Check whether the next frame, enabled action or accessibility node changed. |
| `change` | 147 | Compare a programmatic change with one user action. Check callbacks, logical selection, displayed indicator and the next action separately. |
| `adapter` | 17 | Swap two equal-looking data sets with different IDs. Compare selection, recycled row content and listener owner after the next layout. |
| `scroll` | 184 | Request an off-screen item and interrupt halfway. Compare requested position, consumed distance, final visible range and retained focus. |
| `focus` | 177 | Focus before and after attachment. Switch input methods and remove the target. Compare actual recipient, editing selection and keyboard bounds. |
| `semantics` | 173 | Change the label, action or sensitivity with synthetic content. Compare the exported node, event and accessible next action separately from paint. |
| `listen` | 147 | Register, replace and remove the listener. Repeat one action. Check recipient identity and event count before attributing a visible change. |
| `dispatch` | 143 | Compare down, cancel and completion on overlapping targets. Record the recipient, return value, callback and repaint as separate observations. |
| `callback` | 102 | Compare a base widget with a subclass under the same input. Check callback ordering, required parent call and state before and after each call. |
| `lifecycle` | 145 | Detach, recreate and restore. Compare state with and without a stable ID. Record actual attachment and visibility at each callback. |
| `timing` | 78 | Record the requested time, first changed frame and last frame. Cancel or detach midway. Compare with a clean run at the same clock. |
| `command` | 27 | Check the actual receiver and precondition before a named operation. Record its return or refusal and only then look for a changed screen. |
| `read` | 641 | Read before the action and after layout. Compare with an independent frame or node. Never turn a returned value into an input automatically. |
| `field` | 1 | For `QuickContactBadge` use synthetic contacts. Observe the affected choice list if available. Do not read a protected field as a public setter. |
| `symbol` | 418 | Find a consumer first. Keep equal numbers with different owners separate, especially masks and resource IDs. |
| `bridge` | 42 | Match descriptor and dispatch target. One user gesture must not become a second action because of a bridge. |
| `host` | 339 | Record the Android boundary, surface bounds, clipping, available content and fallback. Leave externally supplied frames and device actions unverified without that host. |
| `context` | 5 | Keep diagnostics and scheduling hints only when they explain a failed or missing observation. |
