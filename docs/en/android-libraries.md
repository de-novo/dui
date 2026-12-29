English | [简体中文](../zh-CN/android-libraries.md) | [한국어](../ko/android-libraries.md)

# Android Views · Material and AndroidX controls

[Entries](android-ui.md) · [Framework XML](android-sdk.md) · [Platform scenarios](android-views.md) · [Bindings](android-controls.md) · [Build and capture](android-host.md) · [Case sources](../evidence/android/libraries/sources.tsv) · [Material host inventory](android-view-host.md) · [Library calls](android-library-ui-calls.md) · [Styles and colors](android-library-resources.md) · [Drawables and motion](android-library-artwork.md)

Keep the concrete class, XML namespace, style owner and state together. For a switch, even two controls with the same superclass and the same model kind have different visual inputs. Start with `AV01` on the framework widget, then compare `AL02` under each library theme. All application outcomes below are **unverified**.

## What was compared

[`dui.tsv`](../evidence/android/libraries/dui.tsv) · [`modules.tsv`](../evidence/android/libraries/modules.tsv) · [`scope.tsv`](../evidence/android/libraries/scope.tsv)

2026-12-29 · [`d36f7504becfc083c7f9d056ebc2516970fb5dfa`](https://github.com/de-novo/dui/commit/d36f7504becfc083c7f9d056ebc2516970fb5dfa). Read Android 37.2 revision 2 and the [host list](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material.txt). The display sample covers 17 of 46 entries. It includes Activity to follow `BottomSheetDialog` through `ComponentDialog` to the framework dialog. All 17 AAR digests matched. For each module compare its pin with the highest numeric three-part release in its Google Maven metadata at collection time. 14 differ. Material 1.14.0, CardView 1.0.0 and CustomView 1.2.0 coincide.

The 31 distinct [AAR](https://developer.android.com/studio/projects/android-library) and source archive pairs give two inspection sets, `pin` and `compare`. A shared archive is `same`. These sets do not resolve a Gradle dependency graph. Check the actual app variant, merged manifest, resource table, runtime class and class loader. The digests identify bytes retrieved from Google Maven. The [host downloader](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L17-L31) has its own repository selection. No host download, build or replay was tested.

## Classes and repeated bindings

[`bindings.tsv`](../evidence/android/libraries/bindings.tsv) · [`views.tsv`](../evidence/android/libraries/views.tsv) · [`open-bases.tsv`](../evidence/android/libraries/open-bases.tsv)

Expand only the declared family prefixes. The 120 bindings resolve to 90 binary classes. `TextView` and `android.widget.TextView` share one. The 38 Material entries in `android` and 30 in `android-material2` share 29 classes, leaving 39 distinct Material owners. Preserve both look records. `MaterialCardView` and `MaterialDivider` even use a `material3` recipe through lookup. This says nothing about a Compose execution.

| Set | Reconciliation | What to check |
| --- | --- | --- |
| 90 | 69 derive from `View`, including 38 framework and 31 library classes. The other 21 include preferences, fragments, a drawable, a dialog, a builder and a layout manager. | Use the actual owner of the resulting pixels. `BadgeDrawable` needs a host. A `TabItem` is a View declaration whose visible tab is built by its parent. Retain deprecated and abstract flags. |
| `pin` | Reverse scan of public library class files found 150 View subtypes and 18 layout parameter types. The views include 31 direct, 30 ancestor-only, 83 without a binding in the chain and 6 abstract. | Check `SwitchCompat` and `MaterialTextView` for extra inputs even when an ancestor matches. Keep layout parameters on the child with the interpreting parent. A public JVM flag can include internal helpers. |
| `compare` | The 168 names remain. The extra `androidx.activity.EdgeToEdge$enableEdgeToEdge$1$2` is a compiler-generated View candidate. In 10 pin and 18 comparison records the superclass chain ends outside the inputs. | No bound class has an open base here. Inspect unresolved bases only if a real layout, drawing, motion or action requires them. Matching names do not imply unchanged behavior. |

## Resource ownership and defaults

[`attributes.tsv`](../evidence/android/libraries/attributes.tsv) · [`groups.tsv`](../evidence/android/libraries/groups.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`options.tsv`](../evidence/android/libraries/options.tsv) · [`public-only.tsv`](../evidence/android/libraries/public-only.tsv) · [`widgets.tsv`](../evidence/android/libraries/widgets.tsv)

For each AAR compare `R.txt`, `public.txt` when present and `res/values/values.xml`. Join a styleable slot by module, version, group, namespace and name. Keep source lines and the array index starting at 0. `android:` identifies framework attributes. Resolve the URI behind a library prefix such as `app:` against the actual merged resources. Verify results in the built app’s resource table.

| Inventory | Host pins | Comparison set | Interpretation |
| --- | --- | --- | --- |
| `R.attr` | 1,566 | 1,474 | Count once per module and name. Pin has 1,472 names declared in that module’s base XML and 94 entries without a local declaration. The comparison has 1,474 local entries. |
| Names | 1,451 | 1,453 | Deduplicated across modules. 19 names occur in several modules. On the pin, 245 also name public Android fields. 161 of those have an [input route](android-inputs.md) under the same spelling. A spelling match does not transfer a route. |
| Groups | 205 | 171 | 169 and 171 have local XML groups. `SearchView` is shared by Material and AppCompat. `Carousel` occurs in Material and ConstraintLayout. Inspect the declaring library. |
| Slots | 2,325 | 2,087 | 2,082 local slots survive. The pin includes 243 extra indexed slots in 7 AARs without matching local XML. The comparison adds 5 local slots in Core. Losing a repeated entry alone does not prove removal of UI. |

Of 2,082 local slots, 1,673 reference library names. The 409 framework slots use 165 distinct names with matching Android 37.2 IDs. 124 names have a registered path. A path may still end in a condition or a reason. `checked` and `text` require looking beyond that list to arguments and content. The option table preserves 472 enum and 129 flag entries. Keep the group for a repeated declaration and combine only supported flags.

Material contributes 864 attribute symbols, 78 groups and 770 slots. 760 symbols occur among the 761 public attribute names. The remaining `scaleLabelWithFontSize` appears at `public.txt` line 1256 and nowhere in this AAR’s `R.txt` or XML or the matching Java and Kotlin source files. Leave its behavior unresolved. Empty, absent and unlisted public records are separate. Never infer visibility or a default from any of them.

In the default Material resources 427 `Widget.*` styles include 224 `Material3`, 127 `MaterialComponents`, 59 `Material3Expressive`, 11 `Design` and 6 `Material`. Another 24 declarations for 23 style names occur under landscape, night, minimum width or API qualifiers. Distinguish implied dotted parents, an explicitly empty parent and a named parent. Check [configuration selection](https://developer.android.com/guide/topics/resources/providing-resources), [style precedence](https://developer.android.com/develop/ui/views/theming/themes), theme overlays, state lists and later setters. The table lists direct item names, leaving the resolved values to the selected build.

## First library comparison

`AL01` · Inflate a short `Button` tag with the actual themed context. AppCompat’s factory can dispatch to a Material inflater, which also specializes `TextView`, `CheckBox`, `RadioButton` and `AutoCompleteTextView`. Compare a fully qualified framework tag and a fully qualified library tag. Save the constructed class, style resource, overlay stack, local theme override, explicit tint and final setter. Repeat in night mode, RTL and with large text.

`AL02` · Compare the [current](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/MaterialInputs.java#L129-L145) and [older](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/OlderCases.java#L38-L48) host inputs with the same initial unchecked, enabled state. Activate once, disable while checked, try activation again and re-enable. Preserve label, callback count, checked state, focus, track, thumb, decoration, ripple and hit rectangle at each checkpoint. Recheck inherited, explicit and removed tint separately.

Both library switches derive from `SwitchCompat`. The `MaterialSwitch` group adds 7 inputs for thumb icon and track decoration. `Widget.Material3.CompoundButton.MaterialSwitch` supplies tint lists. `SwitchMaterial` reads `useMaterialThemeColors` with a false fallback. `Widget.MaterialComponents.CompoundButton.Switch` sets it true. On attachment it fills missing thumb and track tint independently. Neither group identifies `android.widget.Switch`.

## Editing and control state

The [66 versioned source references](../evidence/android/libraries/sources.tsv) span 65 paths and all 39 Material binding owners. Read lines in the specified source JAR, including both endpoints. The reference column points to the relevant public API or guide. XML precedence can change a constructor fallback. For each trial capture the initial owner, action recipient, proposed state, accepted state and visible result.

| Case | Condition and boundary | What to compare |
| --- | --- | --- |
| `AL03` · `TextInputLayout` | Background modes are `0` none, `1` filled and `2` outline. A counter maximum ≤ `0` removes its limit. A counter alone does not truncate text. Nonempty error text can enable error display. | Enter 4 characters with a counter of 3 and no input filter. Check the child value, floating hint, overflow, helper → error → helper, end icon, accessible error and IME hint. Clear the helper separately and remeasure height. |
| `AL04` · `MaterialButton` | Fallbacks are `checkable=false` and `toggleCheckedStateOnClick=true`. An enabled click can toggle a checkable button. Group defaults allow multiple selections and an empty set. | Enable single and required selection, select A then B, and try clearing B by tapping. Capture checked IDs and group shape. Compare direct setter, disabled press and a split button’s primary and secondary actions. Keep invalid child tests separate. |
| `AL05` · `MaterialCheckBox` | `0` unchecked, `1` checked and `2` indeterminate. `isChecked()` only recognizes `1`. The error flag is separate. A chip group defaults to multiple optional selection. | Set `2` then toggle. Expect `1`. Trace state listeners and Boolean listeners separately, plus the spoken state. Contrast a radio tint update with selection, and chip body activation with its close action and focus target. |
| `AL06` · `Slider` | Defaults are `valueFrom=0`, `valueTo=1` and continuous `stepSize=0`. Require strictly increasing endpoints and in-range values. A positive step is a distance. The range and values must land on ticks. | Compare `0..100` by `20` with `AC13`. Expect 6 positions. Try `30` as a step, an off-grid value and a negative setter. Distinguish deferred validation from immediate failure. For `RangeSlider` separate minimum distance in pixels from value units. |
| `AL07` · `BaseProgressIndicator` | During indeterminate display `setProgress` returns early. `setProgressCompat` can store a requested value and switch mode when a progress drawable exists. | Compare visible, hidden and detached calls, interrupted transitions and final fraction. Check ring diameter and track thickness. A loading animation with no target has no determinate fraction to import. |

## Navigation, containers and overlays

| Case | Condition and boundary | What to compare |
| --- | --- | --- |
| `AL08` · `BottomNavigationView` | In Material 1.14.0 the maximum is 6. Adding a 7th item exceeds the menu limit. The rail has no such total limit and has a separate collapsed count of 7. A negative badge number becomes 0. | Select, veto, reselect with a listener, hide a badge and clear its number. Compare destination, selected ID, indicator, text, badge anchor and accessible description. Separate the technical ceiling from how many items fit. |
| `AL09` · `TabLayout` | The tab mode fallback is `MODE_FIXED`. `TabLayoutMediator` needs a pager adapter before attachment. Attaching twice fails. `ViewPager2` with a nonempty adapter bounds the requested page to available indices. | Swipe, tap the selected tab and change the data count. Compare label, indicator, selected page and settled content. Detach before swapping adapters. Repeat with large text and scrollable tabs. |
| `AL10` · `RecyclerView` | `NO_POSITION=-1` can occur before rebinding. `PREVENT_WHEN_EMPTY` permits restoration once there is data. Carousel alignment starts at `ALIGNMENT_START`. | Insert before a checked item, reveal actions on a list card, scroll it out and reuse its holder. Compare item key, adapter position, selected and swipe state, focus, clipping and restored anchor. Observe only attached rows and record off-screen candidates separately. |
| `AL11` · `ConstraintLayout` | `MATCH_CONSTRAINT=0`, with horizontal and vertical bias initially `0.5`. A constrained `0dp` width depends on anchors, sizing mode and limits. `MotionLayout` expects progress in `0..1`. An out-of-range warning alone supplies no clamped position. | Compare two anchors with one missing, RTL with LTR, and large text with a gone sibling. Record resolved edges, baseline, chain, ratio and parent size. Sample both motion endpoints, midpoint and reverse path after attachment. |
| `AL12` · `BottomSheetBehavior` | Starts collapsed, fits content and falls back to non-hideable. The half-expanded ratio defaults to `0.5` and must be strictly between `0` and `1`. The automatic peek sentinel is separate. Otherwise negative peek height becomes `0`. | Trace CoordinatorLayout consumption and settling. Reject external dragging or settling states. A hidden request can be ignored. A dialog may override hideability through cancelability. Compare a separate drawer under start and end locks, changed direction, selection and back. |
| `AL13` · `Snackbar` | Duration tokens are `-2` indefinite, `-1` short and `0` long. Accessibility and actions can affect timeout. Date selection and displayed month differ. Time builder inputs use hours `0..23` and minutes `0..59`. | Compare an action, swipe and timeout against explicit dismissal. For dialogs verify the created window, positive action, cancellation and return of focus. Test date entry in text and calendar modes. Check the selected clock before and after confirmation. Keep invalid values outside the valid app trace. |

## Surface, environment and version changes

| Case | Condition and boundary | What to compare |
| --- | --- | --- |
| `AL14` · `MaterialToolbar` | A changed title centering flag requests layout. A docked bar can receive explicit top or bottom inset padding. A floating bar can override its background tint. | Expand and collapse the app bar, add a trailing action and center a long title. Change floating action button alignment, hide and restore, then shrink and extend. Compare text bounds, cradle, menu displacement, system bars and target area. |
| `AL15` · `MaterialCardView` | The CardView fallbacks are `cardUseCompatPadding=false` and `cardPreventCornerOverlap=true`. Card toggling checks both checkability and enabled state. | Vary radius, elevation and content padding one at a time. Compare shadow extent, content bounds, checked icon, stroke and ripple. Resolve divider start and end in both directions and measure its thickness in pixels. |
| `AL16` · `SearchView` | Resolve the fully qualified owner first. Material’s `setupWithSearchBar` connects a bar and an overlay. Repeated show calls during opening or when shown can return early. | Open twice, type, clear, interrupt dismissal and use back. Record hint, query owner, transition phase, overlay, IME, result rows and restored focus. Repeat an equivalent AppCompat action without assuming the same owner tree. |
| `AL17` · `FontFamily` | Core 1.16.0 → 1.20.0 adds `fontProviderSystemCerts` and `isScrollToTopEnabled`. The index for `fontProviderSystemFontFamily` moves from 7 to 8. `NestedScrollView` in the comparison reads the new flag with a true fallback. | Use bundled fonts or a recorded result. Try provider absent, fallback, 100% and 200% scaling. Inspect the chosen family, baselines and ellipsis. Compare the available scroll action separately. Leave unavailable input unresolved. |

## Evidence and implementation order

1. Confirm `AL01` and `AL02` in the selected build. The [host](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L34-L97) assigns resource numbers and reconstructs styleable tables. It also supplies a [Build bridge](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/android/os/Build.java#L3-L15) and adapts [style lookup](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/com/google/android/material/resources/MaterialAttributes.java#L9-L29) for pickers. Record these differences with every host observation. Use an independent opt-in device comparison for actual inflation, touch, accessibility services, IME and window behavior. Never launch a device on the default path.

2. Compare each accepted value with the [model inputs](android-inputs.md). Record lost state, owner, callback target, range or placement constraints explicitly. Retain a winning style with no concept in `unmodeledStyle`. Resolve only the first gap needed by the observed screen. Preserve separate evidence for conversion, shared layout and both GPUI entry points.

3. Keep the exact before and after images, geometry, accessible output and event sequence. Replay the same transition from a clean start, then after a saved resource change. Mark missing evidence `unverified` and drawing failures `unrenderable (reason)`. Do not promote matches, aliases or host examples into support verdicts.
