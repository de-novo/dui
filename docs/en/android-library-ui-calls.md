English | [简体中文](../zh-CN/android-library-ui-calls.md) | [한국어](../ko/android-library-ui-calls.md)

# Android Views · Library controls and calls

[Library inputs](android-libraries.md) · [Host prerequisites](android-view-host.md) · [Framework calls](android-view-calls.md) · [XML](android-attribute-owners.md) · [Styles and colors](android-library-resources.md)

**Start with `LC13`.** In `members.tsv` line 4014, `setOffscreenPageLimit(int)` appears once. Look up `choices.tsv` lines 344–345 and 353–354. Both versions of `ViewPager2` accept `-1` (default retention policy) or any integer ≥ 1. The method rejects 0. Intersecting the two annotations would discard every valid input. Keep the sentinel, range, exception and current page separate.

[dui `1284a0496caa86f3ac42f4bd7da8131f8a6e590c`](https://github.com/de-novo/dui/commit/1284a0496caa86f3ac42f4bd7da8131f8a6e590c) · [AAR + sources](../evidence/android/libraries/modules.tsv) · [Android 37.2](../evidence/android/entry/archives.tsv) · [`dui.tsv`](../evidence/android/library-calls/dui.tsv)

[`cases.tsv`](../evidence/android/library-calls/cases.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv)

## Which calls can affect this screen?

Each row is a proposed comparison. `cases.tsv` locates 45 source ranges by module, version, file, inclusive lines and file digest. Start from the same saved state, change one input, record any rejection and wait for layout or the named transition before comparing the next action. All observations remain unverified.

| Case | Receiver | Inputs, boundary and observation |
| --- | --- | --- |
| LC01 | [`SwitchCompat`](https://developer.android.com/reference/androidx/appcompat/widget/SwitchCompat) · [`MaterialSwitch`](https://developer.android.com/reference/com/google/android/material/materialswitch/MaterialSwitch) | Check before attachment, then after layout with a window token. Compare immediate thumb placement with the requested 250 ms animation, re-read checked state and description, then vary label visibility, minimum width, split track, icon and track decoration separately. |
| LC02 | [`ChipGroup`](https://developer.android.com/reference/com/google/android/material/chip/ChipGroup) · `MaterialButtonGroup` | With no resolved values, single line, single selection and required selection each fall back to false. Compare `setSingleSelection(boolean)` with a `BoolRes` ID, attempt to clear the last chip, then vary button spacing in px and compare the next layout. |
| LC03 | `MaterialAutoCompleteTextView` | Keep the same adapter. Compare the normal dropdown with the modal popup selected by touch exploration or the library’s Switch Access check. Record the popup owner, focus and chosen item. |
| LC04 | [`Barrier`](https://developer.android.com/reference/androidx/constraintlayout/widget/Barrier) | Mirror `START` from left to right in RTL. Hide an anchor with `GONE`, toggle inclusion and compare `setDpMargin` against px at two densities. Attribute reads have fallbacks `LEFT`, true, 0. Preserve requested and resolved direction. |
| LC05 | `ShapeableImageView` | Change image content padding, then relative view padding. Reverse direction and compare the image rectangle, outer bounds, mask and stroke. Replacing absolute content padding clears the relative values. |
| LC06 | [`RecyclerView.Adapter`](https://developer.android.com/reference/androidx/recyclerview/widget/RecyclerView.Adapter) | Set `setHasStableIds` before registering an observer. Repeat while registered and expect `IllegalStateException`. Change restoration policy separately and record row identity, selection and scroll anchor after reordering. |
| LC07 | `ListItemLayout` | Choose a reveal view or gravity. Compare `STATE_CLOSED`, `STATE_OPEN` and `STATE_SWIPE_PRIMARY_ACTION` with and without animation. Try an invalid state, missing child pair and missing gravity target independently. Record rejection before interpreting offsets. |
| LC08 | `BottomSheetDragHandleView` | An unattached sheet behavior makes the helper return false. Attach it, vary fit to contents and the half-expanded skip condition, then inspect the requested state, settled sheet position and next accessible action. |
| LC09 | `ExploreByTouchHelper` | Give a virtual child text or a description and bounds in the parent or screen. Omit each pair or inject either accessibility focus action. Check the failure independently of the painted child and keyboard focus. |
| LC10 | `DrawerLayout` · `ActionBarOverlayLayout` | In 1.1.1 and 1.2.0 the restricted `setChildInsets` changes its first argument from `Object` to `WindowInsetsCompat`. Compare top inset, status bar background and content bounds. Check the AppCompat override of `fitSystemWindows` separately from `onApplyWindowInsets`. |
| LC11 | [`CoordinatorLayout.Behavior`](https://developer.android.com/reference/androidx/coordinatorlayout/widget/CoordinatorLayout.Behavior) | 1.4.0 adds a request source to `onRequestChildRectangleOnScreen`. The base overload delegates to the older form. Compare overrides with the same rectangle and immediate flag. Record which callback consumed the request and whether a child moved. |
| LC12 | `TextAppearanceSpanCompat` | AppCompat 1.8.0 adds a span. Compare measurement and draw with missing and loaded fonts. At API 29 or later an existing platform span typeface prevents the compatibility replacement. Recheck wrapping before attributing a difference to paint. |
| LC13 | [`ViewPager2`](https://developer.android.com/reference/androidx/viewpager2/widget/ViewPager2) | In 1.0.0 and 1.1.0 start at `-1`, set 1, try 0 and `-2`, then restore `-1`. After idle distinguish attached offscreen children from the visible page. Capture the adapter and layout policy. |
| LC14 | [`Snackbar`](https://developer.android.com/reference/com/google/android/material/snackbar/Snackbar) | Separate indefinite `-2`, short `-1`, long 0 and a positive duration. From API 29 record the recommended timeout for finite requests. On older versions an action plus touch exploration can make the duration indefinite. Compare dismissal, focus and the next available action. |

## Find the matching declaration

[`families.tsv`](../evidence/android/library-calls/families.tsv) · [`classes.tsv`](../evidence/android/library-calls/classes.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [JVM](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.20) · [AppCompat](https://developer.android.com/jetpack/androidx/releases/appcompat) · [JSpecify](https://jspecify.dev/docs/user-guide/)

Read the 17 [library modules](../evidence/android/libraries/modules.tsv) at each of the two previously recorded sets. Of 31 module versions, keep a binary with the public class flag if its superclass chain reaches a listed root. Keep declared public and protected fields, constructors and methods. Look up an inherited call on its owner. The 34 roots cover the chosen controls and nearby screen behavior. Separate interface contracts, unrelated helpers and app classes still require project evidence.

| Count | `pin` | `compare` | Meaning |
| --- | --- | --- | --- |
| Owners | 296 | 299 | 450 distinct module, version and binary triples. Each set includes 5 protected nested types. The comparison also has 2 local classes. |
| `bound` / `via` | 39 / 31 | 39 / 31 | 31 view names and 8 other exact [bindings](../evidence/android/libraries/bindings.tsv). `via` only finds an ancestor. 226 / 229 have neither match. |
| Members | 7959 | 8013 | Excluding synthetic entries leaves 6838 / 6889 public and 569 / 570 protected declarations. |
| `setter` / `listener` | 2102 / 243 | 2115 / 247 | Names suggest where to start. Check the descriptor and call site to identify the actual control and side effect. |
| [`RestrictTo`](https://developer.android.com/reference/androidx/annotation/RestrictTo) | 1160 | 1159 | An annotation on the package, class or member needs scope review. Check nested access and source visibility separately. |
| [`RequiresApi`](https://developer.android.com/reference/androidx/annotation/RequiresApi) | 146 | 143 | Class or member marker. Check the actual target and runtime guard. Counts can overlap. |

Use the binary name, member name, kind and full JVM descriptor. Of 8015 keys, 7957 occur in both sets. 2 occur only on the pin and 56 only in the comparison. An absent declaration can still be inherited. `pinClass` and `compareClass` use file lines with the header at 1. `-` is missing or inapplicable. `arity` counts descriptor arguments. `Integer` stores signed integral constants when present. `Role` uses spelling after separating synthetic members, fields and constructors.

For the shared keys, 7150 match on the recorded member metadata. 711 have matching labels after aligning the top-level JSpecify type position and the declaration slot (`mark-site`). Of 96 other differences, 95 involve marks and 1 is the deprecation of `ComponentDialog.onBackPressed`. Preserve nested type positions. Parameter numbers start at 0. A prefix such as `0=` marks a parameter. Compare AndroidX, JetBrains and JSpecify labels with their locations. Absence gives no nullability guarantee. None of these counts proves runtime equivalence.

## Follow a value to its owner

[`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv) · [`IntDef`](https://developer.android.com/reference/androidx/annotation/IntDef) · [`IntRange`](https://developer.android.com/reference/androidx/annotation/IntRange)

Trace `annotations.zip` by class line, XML file, item number (starting at 1) and slot. Of 354 marks, 344 resolve by descriptor and 10 also need the generic `Signature`. 224 refer to public, 4 to protected, 25 to package and 101 to private declarations. Only the first two groups get a `memberRow`. The 341 `IntDef` marks include 58 flag sets. For the other 13 range marks check the sentinel and the guard together.

1190 references lead to 262 qualified symbols and 323 versioned fields with 24 distinct integer values. Preserve the full symbol and owner. A reused number can mean direction, mode, duration or a state. A flag permits combinations subject to the specific control. An integer annotation alone cannot predict rejection, clamping or a new frame.

When execution is available, compare the original app with a separately captured reference. Save the resolved version, theme, text scale, direction, input order, visible bounds and next action. Repeat `LC01` and `LC03` after each environment change. Check the [model](mobile-model.md), layout and each viewer separately. A missing host, unresolved value or missing reference keeps that step unverified.
