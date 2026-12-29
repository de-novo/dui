English | [简体中文](../zh-CN/android-library-artwork.md) | [한국어](../ko/android-library-artwork.md)

# Android Views · From a resource name to a visible change

[Library styles](android-library-resources.md) · [Library calls](android-library-ui-calls.md) · [Host](android-view-host.md) · [Model](mobile-model.md)

**Start at `files.tsv` line 518.** The Material switch thumb has 4 state items. Pressed comes first, then checked, then the icon condition, then the fallback. Checked and with-icon point to the same picture but have different IDs. Keep both. Use the actual start and end IDs to choose among 8 directed transitions. Record a missing pair separately.

[`files.tsv`](../evidence/android/library-artwork/files.tsv) · [`nodes.tsv`](../evidence/android/library-artwork/nodes.tsv) · [`inputs.tsv`](../evidence/android/library-artwork/inputs.tsv) · [`transitions.tsv`](../evidence/android/library-artwork/transitions.tsv) · [`targets.tsv`](../evidence/android/library-artwork/targets.tsv) · [`timing.tsv`](../evidence/android/library-artwork/timing.tsv)

Trace rows 520, 521 and 526. A checked-to-pressed path requests 100 ms. Checked to unchecked uses 100 ms then 150 ms, with the second segment starting at 100 ms. In the opposite direction those segments swap. Compare this shape change with [thumb position](android-library-ui-calls.md) and [tint](android-library-resources.md) independently. Matching endpoints or total durations cannot establish an intermediate frame.

For LA01, keep the icon present and change only the checked state while the thumb is at rest. The two IDs `checked` and `with_icon` have no direct transition in either direction. Repeat through `pressed`. Both legs now have entries. Check which states the control actually delivers. With no icon, sample immediately before and after 100 ms on the way to unchecked and 150 ms on the way back. The [duration values](../evidence/android/library-resources/scalars.tsv) at lines 2138–2140 resolve to lines 2106–2107. A [state match](https://developer.android.com/guide/topics/resources/drawable-resource#StateList) alone cannot prove a [transition](https://developer.android.com/reference/android/graphics/drawable/AnimatedStateListDrawable) ran.

## Locate the source

[dui `01a11cbda0c954397307d436b92cb865f4c87254`](https://github.com/de-novo/dui/commit/01a11cbda0c954397307d436b92cb865f4c87254) · [AAR](../evidence/android/libraries/modules.tsv) · [Styles](../evidence/android/library-resources/refs.tsv) · [`dui.tsv`](../evidence/android/library-artwork/dui.tsv) · [`roots.tsv`](../evidence/android/library-artwork/roots.tsv) · [`refs.tsv`](../evidence/android/library-artwork/refs.tsv) · [`sources.tsv`](../evidence/android/library-artwork/sources.tsv) · [`values.tsv`](../evidence/android/library-artwork/values.tsv) · [`ids.tsv`](../evidence/android/library-artwork/ids.tsv) · [`strings.tsv`](../evidence/android/library-artwork/strings.tsv) · [`layouts.tsv`](../evidence/android/library-artwork/layouts.tsv)

`roots.tsv` follows all 200 names that ended at library symbols. 173 are file resources, 26 are string keys and 1 is an inline ID. Use `priorRow` with [the style references](../evidence/android/library-resources/refs.tsv). In each set, start at the 173 names and follow local XML value references to files. Keep all qualifier variants. This adds 58, 15 and 7 names on successive steps. The other 213 names can still be requested by a constructor, code, another library or the app.

| Per set | `pin` | `compare` | Interpretation |
| --- | --- | --- | --- |
| Names | 466 | 466 | 246 drawables, 113 layouts, 44 `anim`, 40 `animator`, 18 `interpolator`, 5 `xml`. The separate color lists are in the [style review](android-library-resources.md). |
| Files | 614 | 613 | 381 on the XML reference paths. Compare module, qualified path and digest. 604 file identities are byte-identical, 10 pin and 9 comparison entries are separate. |
| XML | 448 / 1663 | 447 / 1662 | Files and element positions. Each has its own line and parent. 5338 input attributes per set. Exclude 96 / 93 tooling attributes. |
| PNG | 166 | 166 | 110 NinePatch and 56 ordinary images. Dimensions are encoded file pixels. Inspect density, stretch bands, padding and mirroring independently. |
| Layout links | 46 | 46 | 40 includes and 6 stub references. 12 layouts have a `merge` root. Inspect the actual parent and the moment a stub inflates. |
| Motion | 28 / 50 | 28 / 50 | 8 of 9 animated selectors declare 28 transitions with both endpoints. File 442 selects a check mark or a transparent color without a transition entry. 50 animation targets in 24 animated vector files have one name candidate each. Preserve 391 timing records, including groups. |

Line numbers count the TSV header as 1. `files.tsv` uses the module table, `nodes.tsv` uses file and parent lines and `inputs.tsv` uses node lines. `refs.tsv` points to local files, inline ID sources, value rows, [attributes](../evidence/android/libraries/attributes.tsv), earlier [scalars](../evidence/android/library-resources/scalars.tsv), [styles](../evidence/android/library-resources/styles.tsv), [selectors](../evidence/android/library-resources/selectors.tsv) or framework IDs. `-` means absent or inapplicable. Text literals and path geometry use a digest of the whitespace-normalized value. Retain the archive digest to locate the original bytes.

## Check what a reference controls

70 string keys have 2706 declaration sites per set. Separate 18 accessibility-only keys, 8 text, 3 shared, 4 hints, 4 fonts, 15 geometry, 6 vector names, 10 easing values and 2 behavior names. Every key has a base entry. To check a long translation, start with a text or hint role and record the selected locale, line breaks and accessible name.

| Case | `files.tsv` | Boundary and independent check |
| --- | --- | --- |
| LA01 | 518–527 | Compare pressing, releasing, toggling from code and removing the icon. At each change record IDs, vector target, time offset, scale, tint and completion or interruption. Inspect reduced motion separately. |
| LA02 | 267 | The search dropdown defines `@+id/edit_query` at XML line 37. Line 48 uses `@id/android:icon2`. Of 788 distinct normalized XML references, only this spelling lacks a direct match. Compare the linked resource table with `@android:id/icon2` ([`0x01020008`](https://developer.android.com/reference/android/R.id#icon2)) before assigning that ID. Check the edit action and the second icon separately. |
| LA03 | 544, 585, 586 | Rotate the clock view. The merged layouts include different period toggles. Switch to text entry and inspect the inflated stub, replacing its bounds and focus owner only after inflation. Repeat with a larger font. |
| LA04 | 60, 87 | At mdpi inspect both spinner NinePatch files. Both are 20 × 26 encoded pixels. Reverse direction. Record the selected file and the content inset. Change density separately. Equal dimensions leave pixels and stretch areas unresolved. |
| LA05 | 320–322 | The fragment interpolator has a base declaration and an API 21 path variant on the pin. The comparison keeps a base path. Check the app’s actual dependency and minimum API before comparing midpoint and completion. |

[Drawable resources](https://developer.android.com/guide/topics/resources/drawable-resource) · [Animations](https://developer.android.com/develop/ui/views/animations/drawable-animation) · [Timing](https://developer.android.com/guide/topics/resources/animation-resource) · [Layout reuse](https://developer.android.com/develop/ui/views/layout/improving-layouts/reusing-layouts) · [Localization](https://developer.android.com/guide/topics/resources/localization)

These are static links and comparisons to run. No image was decoded for a pixel verdict. Verify the active tree, winning resource, model conversion, geometry, draw, independent reference and regression separately. Preserve any unresolved target or unsupported draw.
