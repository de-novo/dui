# Android grid source

The fixture compares a declared Compose Grid with Android View GridLayout drawn from the lowered neutral plan.

The declared Compose operation is non-lazy `androidx.compose.foundation.layout.Grid` with `GridScope.gridItem` `rowSpan` and `columnSpan`. `LazyVerticalGrid` is a different operation. It is not imported and it is not drawn.

**M1 result: diagnosed loss (L 1944/1944).** The reference reserves two rows for the first item. Dropping the row span moves the blue sibling one column left in View. Preserving the span in the experimental View plan reproduces the reference exactly at both viewports.

![Compose, current View and repaired View at 390 and 1440](evidence/row-span-comparison.png)

## Stable API

Compose BOM `2026.11.01` pins `androidx.compose.foundation:foundation-layout` to `1.13.0`. Foundation `1.13.0` is the stable release of 18 November 2026. The published sources jar contains `commonMain/androidx/compose/foundation/layout/Grid.kt` with no `ExperimentalGridApi` and no `OptIn`. The public call is `Grid` plus:

```kotlin
public fun Modifier.gridItem(
    row: Int = GridIndexUnspecified,
    column: Int = GridIndexUnspecified,
    rowSpan: Int = 1,
    columnSpan: Int = 1,
    alignment: Alignment = Alignment.TopStart,
): Modifier
```

`GridIndexUnspecified` is `0`. `column(size: Dp)` and `gap(all: Dp)` are on `GridConfigurationScope`.

The full `META-INF/com/android/build/gradle/aar-metadata.properties` from `foundation-layout-android-1.13.0.aar` (sha256 `32d2dd25683e8b18fd88370241072acab1cf275646e37cfb6b7677f52e107975`) is [evidence/linux-sdk34/aar-metadata.properties](evidence/linux-sdk34/aar-metadata.properties):

```
aarFormatVersion=1.0
aarMetadataVersion=1.0
minCompileSdk=37
minCompileMinorSdk=1
minCompileSdkExtension=0
minAndroidGradlePluginVersion=9.1.0
coreLibraryDesugaringEnabled=false
```

The layout POM runtime depends on Kotlin stdlib `2.2.20`. The AAR's `classes.jar` contains `androidx.compose.foundation.layout.GridKt` and `GridItem`.

Google Maven publishes AGP `9.1.0` and `9.1.1`. Both plugin and `com.android.tools.build:gradle` POMs return HTTP 200. `9.1.2` returns HTTP 404 for both. The [AGP 9.1.1 release notes](https://developer.android.com/build/releases/agp-9-1-0-release-notes) require Gradle `9.3.1`, JDK 17, and SDK Build Tools `36.0.0`, and say the plugin supports API level 37.0 and lower. The [API level table](https://developer.android.com/build/releases/about-agp) lists API 37.0 as minimum AGP `9.1.1`. It has no 37.1 row.

This build pins AGP `9.1.1`. That version is published, it is at least the AAR floor `9.1.0`, and it is the documented minimum for API 37.0. Unpublished `9.1.2` is not a requirement. `compileSdk` is `release(37) { minorApiLevel = 1 }` because `minCompileMinorSdk` is 1.

BOM `2024.10.01` still resolves `foundation-layout` to `1.7.5`. Those earlier captures held `Grid` or drew `LazyVerticalGrid` as a control. The 972-pixel control is that lazy grid, not this source.

## rowSpan mapping loss

The lowered plan identifies the missing field. The fixed-height Canvas captures isolate its visible effect.

`plan.mjs` reads operation `Grid` and lowers it to View `grid-layout`. Neutral fields are `tracks`, `items`, and `spans`. The `rowSpan` arm keeps authored spans on both sides (`spans.span = 2`) and leaves `rowSpan.span = 2` in `composeResidual`. The diagnostic is `platform-specific-field` on field `rowSpan`. Lowered `viewFields` do not contain `rowSpan`. [ViewGrid.kt](src/test/java/sh/dui/gridsource/ViewGrid.kt) uses one row when the plan omits the row span and passes the declared column span to the column spec. The stable `gridItem` row span is dropped on the way to View. The M1 [plan](evidence/plan.json) records the baseline and repair. The original coupled `rowSpan` arm scores zero at both widths. The fixed-height `row2-height1` arm separates sibling placement from the height of the colored mark.

The archived plan contains five arms. Four additional baseline arms cross row spans of one and two cells with explicit child heights of one and two cells. Width stays fixed. The placement check compares the spanning child’s height and the final sibling’s bounds at both heights and viewports.

Two additional View replays keep the same row-span-two Compose inputs and child heights. A fixture-only copy of the Compose and View registry row admits the per-item `rowSpan` map. The View uses the resulting row and column specs. The plan generator copies the fields independently for each arm so that a candidate-only edit cannot alter the source or another height’s control. Two fixed-width column controls bring the total to thirteen arms.

For each repair the capture records both View errors against the same Compose frame, source frame stability, and the final sibling’s bounds. The column control varies column span and explicit width together. It checks that the doubled width follows the declared item in the unseen case and that identical View inputs draw identical frames. A positive result for this control alone cannot establish that column occupancy moved a sibling. [Source tests](plan.test.mjs)

The fixed-width pair holds all three marks at 54×18 dp and changes only the first item's column span. Before the change the first two marks occupy adjacent tracks. Afterwards the two following marks occupy adjacent tracks. This gives the wrap-content View grid two single-column widths in both cases. The scorer checks the observed track spacing, fixed origin, sibling positions, visible colors, full-frame differences and independent repeats at both viewports. An inconclusive source or unstable repeat leaves the comparison open. The opt-in capture writes `column-placement.json` alongside the raw report. Source-only tests exercise the decision with constructed observations. [Scorer](column-placement.mjs) · [Scorer tests](column-placement.test.mjs)

For the M1 ledger, the primary unextended fixture is `row2-height1` at both viewports. It declares a two-row span and a one-cell painted height. Compare its first independent Compose and View frames over the entire bitmap. Check both redraws, the `row1-height1` source control and the lowered plan before assigning a verdict. The two repair arms have separate results.

## M1 Canvas measurement

The approved reference for this round is Robolectric 4.16.1 with native graphics at SDK 33 and mdpi. ComposeView and Android View each draw into a bitmap-backed Canvas. The harness checks a native color readback, the exact frame dimensions (390×844 and 1440×920), and each arm’s own repeat. It writes full-frame RGB difference counts and cropped comparison plates. The emulator framebuffer remains deferred.

| Full-frame result on `row2-height1` | 390×844 | 1440×920 |
|---|---:|---:|
| Current View vs authored Compose, max RGB channel difference >20 | 1,944 | 1,944 |
| View preserving row span vs the same Compose frame | 0 | 0 |
| Within-toolkit repeat, Compose / View | 0 / 0 | 0 / 0 |
| Nonblank pixels, Compose / current View | 2,916 / 2,916 | 2,916 / 2,916 |

The 54×18 px blue sibling starts at (62, 26) in Compose and (8, 26) in the baseline View. The two disjoint rectangles explain the full 1,944-pixel difference. Holding the first item at twice the height also produced 1,944 differences and the same zero-error repair. Both fixed-width column-span controls matched at both widths. All 104 raw frame hashes reproduced in a separate Gradle invocation. AGP 9.1.1 emitted its tested-through-37.0 warning and both Gradle tests passed on the installed 37.1 platform.

[M1 host](evidence/host.txt) · [Build log](evidence/gradle.txt) · [Counts and bounds](evidence/results.json) · [Column controls](evidence/column-placement.json) · [Frame hashes](evidence/frame-sha256.json) · [390 plate](evidence/plate-paired-390.png) · [1440 plate](evidence/plate-paired-1440.png)

## Earlier Linux build attempt

The November 28 build ran on Linux Boat VM `bx_8n7e9nby`. Compile SDK 37.1 is a build prerequisite for the fixture even when its runtime reference is Robolectric SDK 33. SDK download was disabled.

The prior failed log, from the unpublished AGP `9.1.2` pin, is kept at [evidence/linux-sdk34/prior-agp-9.1.2/gradle.txt](evidence/linux-sdk34/prior-agp-9.1.2/gradle.txt).

[evidence/linux-sdk34/host.txt](evidence/linux-sdk34/host.txt), 2026-11-28T20:08:24Z:

- Linux `box-node-a419d49b899014c0`
- JDK Temurin `21.0.13.1` at `/tmp/temurin21` (meets the JDK 17 minimum). System JDK `11.0.31` is also installed. No JDK 17 directory.
- Gradle `9.3.1` at `/tmp/gradle-9.3.1`. The official `gradle-9.3.1-bin.zip` sha256 is `b266d5ff6b90eada6dc3b20cb090e3731302e553a27c5d3e4df1f0d76beaff06`. The previously installed Gradle is `8.12`, which cannot apply AGP 9.1.1.
- `ANDROID_HOME=/home/user/android-sdk`
- platforms `android-34` (`AndroidVersion.ApiLevel=34`)
- build-tools `34.0.0`
- no `android-37`, `android-37.1`, or other platform 37.1 cache under `/home/user`, `/opt`, `/tmp`, or `/usr/local`

Gradle resolved `com.android.tools.build:gradle:9.1.1` to `gradle-9.1.1.jar` (12,672,006 bytes, sha256 `15faaba5c8ddf63e8d5972c98d9de691678d542fa5eca40e9b7e87e5e8e83e64`). It did not resolve `foundation-layout-android-1.13.0.aar`; configuration stopped first.

[evidence/linux-sdk34/gradle.txt](evidence/linux-sdk34/gradle.txt) exited 1 after 33s:

```
WARNING: We recommend using a newer Android Gradle plugin to use compile SDK version 37.1

This Android Gradle plugin (9.1.1) was tested up to compile SDK version 37.0.

FAILURE: Build failed with an exception.

* What went wrong:
Could not determine the dependencies of task ':testDebugUnitTest'.
> Failed to find target with hash string 'android-37.1' in: /home/user/android-sdk
BUILD FAILED in 33s
```

The warning is recorded and not suppressed. The hard failure is the missing `android-37.1` platform. AGP 9.1.1's notes also name Build Tools `36.0.0`; this run still has `34.0.0` and did not reach a build-tools error. There is no whole-frame count, repeat, nonblank count, or plate.

## Earlier Linux assessment of Robolectric without AGP

Not feasible on the jars already on this VM, and it was not run.

`/opt/kotlinc` is Kotlin `2.1.0` with that compiler's `compose-compiler-plugin.jar`. The layout POM requires Kotlin stdlib `2.2.20`. The only `android.jar` is API 34. There is no Robolectric jar and no `android-all` jar. The layout AAR was not in a Gradle cache on the VM. An API 37.1 `android.jar` would be an SDK platform package, and this run does not install one or accept a license. No pixels come from this path.

## Reproduce

Validate the current source plan without invoking Gradle, an Android SDK, or a renderer.

```sh
sh experiments/style-wrapper-round2/android-grid-source/run.sh --plan-only
```

The script prints a fresh temporary directory for each invocation. Source-only output contains the test log and the thirteen-arm plan. The checked-in [five-arm plan](evidence/linux-sdk34/plan.json) belongs to the recorded build failure.

For a Canvas capture on an authorized host with the required SDK already installed, run the same script without `--plan-only`. A completed capture writes `results.json`, whole frames and the two plates in the new directory. A Gradle failure leaves its log and exit status there. Compare the recorded differences against each arm’s repeat before interpreting pixel parity.


The M1 capture used the following environment with the Gradle 9.3.1 `bin` directory on `PATH`.

```sh
export ANDROID_HOME="$HOME/Library/Android/sdk"
export JAVA_HOME=/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home
sh experiments/style-wrapper-round2/android-grid-source/run.sh
node experiments/style-wrapper-round2/checklist.mjs --evidence
```

The runner writes each new capture to a separate temporary directory. The last command verifies the published ledger against the checked-in evidence.
