English | [简体中文](../zh-CN/android-view-host.md) | [한국어](../ko/android-view-host.md)

# Android Views · Material host inputs

[Host limits](android-host.md) · [Earlier library sample](android-libraries.md) · [Call order](android-view-calls.md) · [XML ownership](android-attribute-owners.md) · [Compose host inputs](android-compose-host.md)

**Check the Material archive before comparing controls.** On 2026-12-29 a direct GET of the host-selected URL for line 45 returned HTTP 404. The Google Maven copy of `material-1.14.0.aar` matched the pinned digest. With no cached file the reviewed loader would stop on that response. With matching cached bytes it skips the request. Host setup, build, execution and all UI outcomes remain unverified.

[dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [`material.txt`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/material.txt) · [`libraries.mjs`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L18-L31) · [Google Maven](https://developer.android.com/build/remote-repositories) · [Material 1.14.0](https://github.com/material-components/material-components-android/releases/tag/1.14.0)

[`artifacts.tsv`](../evidence/android/view-host/artifacts.tsv) · [`archives.tsv`](../evidence/android/view-host/archives.tsv) · [`dui.tsv`](../evidence/android/view-host/dui.tsv)

Read `pinLine` and `sha256` against the 46-entry list. `receipt` identifies the archive inspected. `hostUrl` follows the downloader’s repository choice. For `hostProbe=same` the addresses coincide. For 45 and 46 the addresses differ. Compare `curl -sSL -o /dev/null -w "%{http_code}" URL` on each URL and check any successful download against the pin. The coroutine archive on 46 returned 200 with the expected bytes. HTTP availability can change. A missing download is distinct from a failed control comparison.

## What the other archives add

| Pinned scope | Classes | Public JVM | `View` | `LayoutParams` | `R.txt` | `attr` | `styleable` | Slots |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [17](android-libraries.md) | 3378 | 1511 | 150 | 18 | 9767 | 1566 | 205 | 2325 |
| 29 | 1836 | 1241 | 0 | 0 | 136 | 12 | 5 | 33 |
| 46 | 5214 | 2752 | 150 | 18 | 9903 | 1578 | 210 | 2358 |

All 38 AAR and 8 JAR digests matched. Count the top-level JARs and each AAR’s `classes.jar`. Search by complete binary name and follow superclasses through the pinned Android 37.2 SDK. No duplicate class appears in these inputs. All 168 public View or parameter candidates are already in [the library table](../evidence/android/libraries/views.tsv). A public JVM flag does not guarantee a supported authoring API. Additional archives still affect measurement, state and motion.

[`recovered.tsv`](../evidence/android/view-host/recovered.tsv) · [`stdlib.tsv`](../evidence/android/view-host/stdlib.tsv) · [`nested.tsv`](../evidence/android/view-host/nested.tsv) · [`emoji.tsv`](../evidence/android/view-host/emoji.tsv)

Revisit [the missing bases](../evidence/android/libraries/open-bases.tsv). Eight of 10 pin rows reach `constraintlayout-core` 1.1.1, one reaches `versionedparcelable` 1.1.1 and one needs [`kotlin-stdlib` 2.2.10](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/setup.sh#L31). Across all 46 entries, 141 public chains reach 10 Kotlin types beyond the list. Adding this standard library closes those superclass walks. This does not cover all interfaces, method dependencies, class loading or project-specific version selection.

For the 18 comparison rows use only their published dependency evidence. The POMs lead to [ConstraintLayout](https://developer.android.com/jetpack/androidx/releases/constraintlayout) core 1.1.2, Kotlin 2.2.20, VersionedParcelable 1.1.1 and NavigationEvent 1.0.0. Follow the last module’s Android runtime variant. All targets were found. Keep those archives outside the host pin count.

The [classpath list](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-controls.mjs#L69-L81) takes direct JARs and `classes.jar`. The AARs also contain 6 lint archives and `emoji2/libs/repackaged.jar`. The latter contains 49 class files. Four primary Emoji2 classes reference its `MetadataList` binary name. That nested path is absent from the list construction. Before blaming the font, check whether another classpath entry supplies the class and whether loading actually reaches it. A missing-class error has not been observed.

## Follow a resource by name

[`loader-slots.tsv`](../evidence/android/view-host/loader-slots.tsv) · [`other-resources.tsv`](../evidence/android/view-host/other-resources.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`R.java`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L66-L73)

The added set contributes 136 symbol rows. [Loader](https://developer.android.com/jetpack/androidx/releases/loader) has 93 repeated non-styleable entries and no local values XML. Its 12 attribute names already occur in the earlier sample, leaving 1,451 distinct names. The other 5 entries are 4 owner or parent IDs and a startup string. Count 5 array declarations separately from 33 indexed slots. `priorRows` points to physical lines in the earlier table, starting at 1 including the header.

Match by declaring module, group, namespace and name. The 21 framework slots and 8 library slots agree with Core’s local index. In `FontFamily`, Loader positions 2–5 match Core 3–6 because Core has `fontProviderFallbackQuery` at 2. Compare fetch strategy, timeout, package and query individually. Change a local font, allow a fallback, then check chosen face, line height and final wrap in the actual built resource table. Local array offsets alone cannot identify the winner.

## UI checks for the next build

[`sources.tsv`](../evidence/android/view-host/sources.tsv)

The 23 source ranges cover 15 source files from 12 added modules. Keep the other dependencies as context until a screen needs them. For each row record the build, initial state, action, reset and the first different frame. Repeat with large text and a theme change separately. Compare the model, both renderers and an independent reference at identical input and time.

| Case | Branch and first observable difference |
| --- | --- |
| `AH01` · [Core](https://developer.android.com/jetpack/androidx/releases/core) | Set `isVisible=false`, then `isInvisible=true` on the middle of three rows. The former selects `GONE`, the latter `INVISIBLE`. Compare the lower row’s position, focus and action. Restore visibility. Change a margin with `updateLayoutParams` and verify the parent receives the reassignment. |
| `AH02` · `ViewTree` | Provide a disjoint parent tag, then attach a real parent. The former is a fallback in the Core helper. The pinned saved-state lookup instead walks view parents. Record the actual registry owner, field value and selection before and after recreation. A tag alone proves no restoration. |
| `AH03` · `CursorAdapter` | Bind, reuse, return an empty result and restore data. `swapCursor` returns the prior cursor on replacement. `changeCursor` closes the old one. Reusing the same cursor can yield `null`. Compare the callback, bound row identity, focus and empty state independently. |
| `AH04` · `ConstraintWidget` | Hold both anchors. Compare spread, wrap, percent and ratio with default bias 0.5. Remove one anchor and change direction. Compare actual solved edges before mapping geometry. Keep the solver’s resolved ratio flag separate from a requested mode. |
| `AH05` · [SpringForce](https://developer.android.com/jetpack/androidx/releases/dynamicanimation) | Initial stiffness 1500 and damping ratio 0.5. Stiffness must exceed 0. Damping permits 0 and rejects negatives. Inspect a midpoint and interruption. A lookup interpolator separately maps inputs at and beyond 0 and 1 to the endpoints. Do not use it to bound a spring. |
| `AH06` · [RoundedPolygon](https://developer.android.com/jetpack/androidx/releases/graphics) | Start with 3 vertices. Try an odd coordinate count, fewer than 6 coordinates and a mismatched rounding list separately. For a valid pair compare cubic geometry and clipping at progress 0, 0.5 and 1 in both directions. |
| `AH07` · [Emoji2](https://developer.android.com/jetpack/androidx/releases/emoji2) | Start with one sequence at the wrap boundary. Compare the default `Integer.MAX_VALUE` limit with 0 and 1. A negative maximum is rejected. Delay initialization, remove the filter or detach the editor. Compare span width from font metrics, selection and wrapping only after a real replacement. |
