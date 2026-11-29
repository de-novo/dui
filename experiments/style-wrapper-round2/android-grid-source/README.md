# Android grid source

Owned directory: `experiments/style-wrapper-round2/android-grid-source`. The registry was read and not edited. No other experiment, production tree, commit, or GitHub change.

The declared Compose operation is non-lazy `androidx.compose.foundation.layout.Grid` with `GridScope.gridItem` `rowSpan` and `columnSpan`. `LazyVerticalGrid` is a different operation. It is not imported and it is not drawn.

No paired pixels were captured. The fixture status is **pixel unverified**. That status is separate from the `rowSpan` mapping loss diagnosed by the registry plan.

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

The full `META-INF/com/android/build/gradle/aar-metadata.properties` from `foundation-layout-android-1.13.0.aar` (sha256 `32d2dd25683e8b18fd88370241072acab1cf275646e37cfb6b7677f52e107975`) is [evidence/aar-metadata.properties](evidence/aar-metadata.properties):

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

This diagnosis comes from the registry plan and the View drawer. It does not come from a bitmap.

`plan.mjs` reads operation `Grid` and lowers it to View `grid-layout`. Neutral fields are `tracks`, `items`, and `spans`. The `rowSpan` arm keeps authored spans on both sides (`spans.span = 2`) and leaves `rowSpan.span = 2` in `composeResidual`. The diagnostic is `platform-specific-field` on field `rowSpan`. Lowered `viewFields` do not contain `rowSpan`. [ViewGrid.kt](src/test/java/sh/dui/gridsource/ViewGrid.kt) draws a row spec of `GridLayout.spec(UNDEFINED, 1)` and puts the span only on the column spec. The stable `gridItem` row span is dropped on the way to View. [evidence/plan.json](evidence/plan.json) records that plan. `node --test plan.test.mjs` passed locally and on the VM. There is no pixel delta for this arm.

The archived plan contains five arms. The current fixture adds four unmeasured controls named `row1-height1`, `row2-height1`, `row1-height2`, and `row2-height2`. Each uses a one-column item followed by two siblings. Both toolkits receive the same explicit child height, while only Compose receives the authored row span. For each height the report compares the measured child height and the final sibling’s x/y coordinates. It records an isolated placement loss when the child's height stays fixed, Compose's sibling moves and pixels change, the View sibling and pixels stay fixed, and both pairs have stable nonblank captures. A positive overall finding requires these controls at both heights and both widths. There is no capture for this revision.

## Pixel status

Pixel unverified. The test would record whole-frame `deltaOver20`, a second independent draw, nonblank counts, and `plate-paired-390.png` / `plate-paired-1440.png` at 390×844 and 1440×920. None of those files exist. No count was invented.

## Measurement

Scratch `/tmp/android-grid-source` on running Boat `bx_8n7e9nby` (`dui-render-web`). No create, fork, or resume. The VM was not stopped. A field-replay unit test was already running there; this build started after that Java process had exited. `GRADLE_USER_HOME=/tmp/android-grid-gradle-user`. `android.builder.sdkDownload=false`. No SDK license file was written. License hashes were unchanged (`android-sdk-license` 41 bytes, `android-sdk-preview-license` 33 bytes). `.knownPackages` stayed 16 bytes and its mtime changed.

The prior failed log, from the unpublished AGP `9.1.2` pin, is kept at [evidence/prior-agp-9.1.2/gradle.txt](evidence/prior-agp-9.1.2/gradle.txt).

[evidence/host.txt](evidence/host.txt), 2026-11-28T20:08:24Z:

- Linux `box-node-a419d49b899014c0`
- JDK Temurin `21.0.13.1` at `/tmp/temurin21` (meets the JDK 17 minimum). System JDK `11.0.31` is also installed. No JDK 17 directory.
- Gradle `9.3.1` at `/tmp/gradle-9.3.1`. The official `gradle-9.3.1-bin.zip` sha256 is `b266d5ff6b90eada6dc3b20cb090e3731302e553a27c5d3e4df1f0d76beaff06`. The previously installed Gradle is `8.12`, which cannot apply AGP 9.1.1.
- `ANDROID_HOME=/home/user/android-sdk`
- platforms `android-34` (`AndroidVersion.ApiLevel=34`)
- build-tools `34.0.0`
- no `android-37`, `android-37.1`, or other platform 37.1 cache under `/home/user`, `/opt`, `/tmp`, or `/usr/local`

Gradle resolved `com.android.tools.build:gradle:9.1.1` to `gradle-9.1.1.jar` (12,672,006 bytes, sha256 `15faaba5c8ddf63e8d5972c98d9de691678d542fa5eca40e9b7e87e5e8e83e64`). It did not resolve `foundation-layout-android-1.13.0.aar`; configuration stopped first.

[evidence/gradle.txt](evidence/gradle.txt) exited 1 after 33s:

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

## Robolectric without AGP

Not feasible on the jars already on this VM, and it was not run.

`/opt/kotlinc` is Kotlin `2.1.0` with that compiler's `compose-compiler-plugin.jar`. The layout POM requires Kotlin stdlib `2.2.20`. The only `android.jar` is API 34. There is no Robolectric jar and no `android-all` jar. The layout AAR was not in a Gradle cache on the VM. An API 37.1 `android.jar` would be an SDK platform package, and this run does not install one or accept a license. No pixels come from this path.

## Reproduce

On a machine that already has the SDK, JDK, and Gradle named above:

```sh
bash experiments/style-wrapper-round2/android-grid-source/run.sh
```

The plan test also runs without the SDK:

```sh
node --test experiments/style-wrapper-round2/android-grid-source/plan.test.mjs
```
