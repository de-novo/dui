English | [简体中文](../zh-CN/android-compose-host.md) | [한국어](../ko/android-compose-host.md)

# Compose UI · Which screen can the Android host exercise?

[Android host](android-host.md) · [Material Views](android-view-host.md) · [Compose](android-compose.md) · [SDK](android-compose-sdk.md) · [#1495](https://github.com/de-novo/dui/issues/1495) · [Compose frame evidence](android-compose-observations.md)

For `AC03`, inspect the recorded control and its typeface. For `AC02`, locate the application build first. The [host](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L20-L65) constructs its own content, restores an empty saved state and supplies a resumed lifecycle when one is missing. Its [58 libraries](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/compose.txt#L1-L58) omit both `activity-compose` and `material3-android` used by the [settings screen](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55). Replaying this list cannot establish the state or pixels of that activity.

2026-12-29 · [dui `26c6fe60389fa7884a05565451ca4b009087b67b`](https://github.com/de-novo/dui/commit/26c6fe60389fa7884a05565451ca4b009087b67b) · [`dui.tsv`](../evidence/android/compose-host/dui.tsv) · [`archives.tsv`](../evidence/android/compose-host/archives.tsv) · [`setup.tsv`](../evidence/android/compose-host/setup.tsv) · [`platform.tsv`](../evidence/android/compose-host/platform.tsv)

This is a static review of existing sources, archives and class files. No application, host, compiler, emulator or simulator ran. A conditional failure below is a test target. Runtime reachability, conversion, drawing and independent comparisons remain **unverified**.

## Check the first scroll before trusting an interaction

[`build-refs.tsv`](../evidence/android/compose-host/build-refs.tsv) · [`reads.tsv`](../evidence/android/compose-host/reads.tsv) · [`sources.tsv`](../evidence/android/compose-host/sources.tsv) · [`dispatcher.tsv`](../evidence/android/compose-host/dispatcher.tsv)

The [host class](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/material-src/android/os/Build.java#L7-L29) exposes `SDK_INT`. It omits [`SDK_INT_FULL`](https://developer.android.com/reference/android/os/Build.VERSION#SDK_INT_FULL), which distinguishes minor SDK versions. The Layoutlib archive contains the field under `android.os._Original_Build$VERSION`, a different binary name. Of 310 field references to `Build` or `Build.VERSION` in library constant pools, 308 match the supplied declarations. The other 2 lead to 3 `getstatic` instructions. The [Android 37.2 sources](../evidence/android/entry/archives.tsv) in `src/android/os/Build.java` lines 456, 1294–1300 and 1515–1534 identify the thresholds.

| Path and source line | When the full version is read | What to preserve |
| --- | --- | --- |
| `AndroidComposeView` · 3761 | During a scroll change at major API ≥ 36. The next comparison asks for 36.1. | Offset, visible key, accessibility notification and view tree observer before and after the call. |
| `AndroidComposeView` · 2942 | Rotary focus navigation outside touch mode, scroll axis ≠ 0 and major API ≥ 37. Compare against 37.1. | Compare an axis value of 0 and touch mode separately. Record focus target, threshold and event consumption. |
| `BuildCompat.isAtLeastB_1` · 338 | If called at major API ≥ 36. Tests 36.1. | First identify an actual caller. This reference alone cannot establish a screen change. |

Both platform archives record 37.2. If the supplied class is selected and the JVM resolves this missing field, [field resolution](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-5.html#jvms-5.4.3.2) fails with `NoSuchFieldError`. Record the class origin, actual version, first failed instruction and last successful frame. Keep a successful first paint distinct from a completed scroll.

## Match the inputs before comparing pixels

[`compiler.tsv`](../evidence/android/compose-host/compiler.tsv) · [`fixture.tsv`](../evidence/android/compose-host/fixture.tsv) · [`differences.tsv`](../evidence/android/compose-host/differences.tsv) · [`duplicates.tsv`](../evidence/android/compose-host/duplicates.tsv) · [`symbols.tsv`](../evidence/android/compose-host/symbols.tsv) · [`resource-refs.tsv`](../evidence/android/compose-host/resource-refs.tsv)

All 58 library and 13 setup hashes matched, including both native alternatives. Count only the selected native payload on a single host. Table references use 2 for the first data row. Archive and source line numbers start at 1.

| Boundary | Static result and remaining check |
| --- | --- |
| [Layoutlib](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/setup.sh#L8-L38) · [Studio](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L33-L53) | 17.1.1 with tools 32.5.3. Set the matching native target. The setup defaults to `mac-arm` while Studio chooses `linux` on a non-Mac host. Each has 272 files. The 268 shared paths have identical bytes, including 208 font files. The 4 paths unique to each side cover native libraries and their licenses. Matching inputs do not establish equal rasterization. |
| [Libraries](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/libraries.mjs#L79-L100) · [AAR](https://developer.android.com/studio/projects/android-library) | 44 AARs and 14 JARs contain 10427 ordinary class entries, 7571 public. Exclude module descriptors and multi-release metadata. Use the 14 direct JARs and the main class archive of each AAR. Record 15 lint archives, an inspector archive and the 4 native files in `graphics-path` separately. Their presence cannot establish loading. |
| [Classpath](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-controls.mjs#L74-L129) | Compare these libraries with the 9 selected setup JARs before generated classes. Of 43435 distinct class paths, 58 appear twice. The 57 annotation classes match byte for byte. `ListenableFuture` has matching public signatures but different bytes. Check which class is loaded before reporting a conflict. |
| [Kotlin](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/build.gradle.kts#L4-L24) · [Gradle](https://docs.gradle.org/current/userguide/dependency_locking.html) | The project selects Kotlin and Compose plugin 2.5.0 and JDK 21. Of 20 locked coordinates, 3 also occur in the library list. Compare the standard library 2.5.0 / 2.2.20, coroutines 1.8.0 / 1.9.0 and annotations 13.0 / 23.0.0 by configuration. The launcher filters setup standard library 2.2.10. Inspect the actual compile and process paths separately. |
| [Fixture](../evidence/android/trials/modules.tsv) · [SDK](../evidence/android/compose/modules.tsv) | Of 14 Compose host archives at 1.14.0-alpha01, 10 match earlier SDK digests. Compare 13 common modules against the 19 fixture references. Of 34363 fixture and 35102 host public member keys, 33935 match. Inspect the 1167 host-only and 428 fixture-only keys by binary owner, member kind, name and descriptor. Include synthetic keys. An unmatched key may reflect a changed descriptor. The other 6 fixture references have no module in this list. |
| `R.txt` | 427 symbols cover 264 distinct type and name pairs. Also retain 19 arrays and 120 indices. All 289 constant-pool references have matching owners, fields and descriptors. The 5 cross-module references concern consumed insets, lifecycle and saved state. Verify the effective resource IDs, owner and selected configuration on the original screen. |

## First observations to request

The [host record](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Host.java#L59-L111) links the supplied tree to geometry and parts. Its [hardware flag](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L85-L92) is set by the host. Record real draw output separately. [Preview](https://developer.android.com/develop/ui/compose/tooling/previews) and [screenshot testing](https://developer.android.com/develop/ui/compose/tooling/screenshot-testing) can supply isolated controls without an emulator. Keep an independent [application test](https://developer.android.com/develop/ui/compose/testing) on a device or an opt-in emulator outside the default path.

| Case | Observation and comparison |
| --- | --- |
| CH01 | Run the same text control twice on fresh pages, then reuse the root. Track the lifecycle owner and both dispatcher fields from `dispatcher.tsv`. A missing second effect requires a clock and callback trace before attributing stale text to conversion. |
| CH02 | Keep the font file fixed. Separate display density from font scale, then switch theme. Compare line count, glyph advances, scaled bounds and foreground. Recheck with the application font fallback. |
| CH03 | With an actual scrollable screen, compare no movement, first consumed scroll and a cancelled gesture. Record the conditional reads above, bounds and next reachable action. Preserve unresolved evidence if the host has no such case. |
| CH04 | On `AC02` compare switches separately and together. Repeat after recreation. Compare the application’s initial and restored state with a fresh host and a reused owner. Keep the app trace, model facts, GPUI rendering and native reference as separate artifacts. |
