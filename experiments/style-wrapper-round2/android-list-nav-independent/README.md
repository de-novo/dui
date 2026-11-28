# Independent Compose authoring and Android View/Fragment

v1 separates the two inputs the shared-plan run mixed. Compose reads a frozen author declaration that `lower()` does not produce. View reads `compile().extract` then `lower()` `plan.fields`. The named native equivalent of UIKit in this v1 is Android View for list items and Fragment for navigation.

Recorded run: `evidence/results.json` (`status` `recorded`), 2026-11-28T19:55:00Z through 19:55:51Z. `gradle_exit=0`. JUnit `IndependentTest > independentArms` passed. `BUILD SUCCESSFUL in 50s`. `license_files_changed=no`. `score.py` checked all 176 frame SHA-256 values against the file bytes: `shaMismatches` 0. Compact tables are `evidence/stats.json`.

Frame names are `frames/list-{mutation}-{arm}-{width}-{phase}.png` and `frames/nav-{mutation}-{arm}-{width}-{phase}.png`, plus `-crop`. List and navigation each keep their own `repeat` file. Plates, same bytes at both widths because the crops are fixed dp at density 1:

| plate | pixels | sha256 |
| --- | --- | --- |
| `evidence/plate-list-390.png` and `evidence/plate-list-1440.png` | 4888×120 | `41ad9517083ee3adae430c12e41a1d4b30d9f80c6e1be1ef2a77d6662048dad3` |
| `evidence/plate-nav-390.png` and `evidence/plate-nav-1440.png` | 3272×180 | `b11a61f8a59426a76be6efa4534d4845e39a2af09671697051316d87b62cd6c0` |
| `evidence/plate-marker-390.png` and `evidence/plate-marker-1440.png` | 1960×180 | `a9c7c0581906ef4f16587d8dd03975ef49ec0cadc8cc5bc7ece927c85e5ff4a7` |

Wrong-arm plates are `evidence/wrong-arm/`. A channel delta above 20 is painted red.

## Environment

Boat `bx_8n7e9nby` (`dui-render-web`), left idle for other assigned work. `evidence/host.txt` uname is `Linux box-node-a419d49b899014c0 6.8.0-117-generic`. JDK `21.0.13.1` Temurin at `/tmp/temurin21`. Gradle 8.12. Kotlin 2.0.21. `ANDROID_HOME=/home/user/android-sdk`, `platforms=android-34`. `sdkDownload=false`. `GRADLE_USER_HOME=/tmp/android-list-nav-independent-gradle` (not copied). `emulator` empty. `/dev/kvm` present and unused. Node `v24.22.1` wrote `evidence/plan.json` (`authored-keys=a,b,c,d`, `plan-keys=p,q,r,s`).

`results.json` `oracle.label`:

`org.robolectric:robolectric:unknown @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise ComposeView.draw onto the same native Canvas. View pixels are View.draw. List identity is LazyListItemInfo.key and RecyclerView stable item ids. Navigation history is NavController.currentBackStack. Not an emulator framebuffer.`

`robolectricPackageVersion` is null. The lock pins `org.robolectric:robolectric:4.16.1`. Runtime SDK is 33. Qualifiers include `mdpi`. Density is 1.0 at 390×844 and 1440×920. The first Compose capture kind is `compose-view-draw-after-ComposeTimeoutException`. Later Compose captures are `compose-view-draw-after-prior-ComposeTimeoutException`. View captures are `view-canvas-draw`.

Synthetic oracle, before any frame: 1×1 white nonblank 0, 1×1 black nonblank 1. Definition: any RGB channel below 250, bitmap only. `passed` true.

Classpath probe, `jar` null on every class:

| probe | loadable | class |
| --- | --- | --- |
| `recyclerView` | true | `androidx.recyclerview.widget.RecyclerView` |
| `navController` | true | `androidx.navigation.NavController` |
| `navHostFragment` | true | `androidx.navigation.fragment.NavHostFragment` |
| `composeNavigator` | true | `androidx.navigation.compose.ComposeNavigator` |

Paint is the prior `Scenes.kt`, `Measure.kt`, and `RouteFragment.kt` through symlinks. Recorded source SHA-256: scenes `3508acb5e6cfd465f6e80a8a173c0932d8dbcf88eab4d840b58cd04b504e96bc`, measure `9bed0d0ddb777ccd08ba38ec6da96110d0ad4ef7f11ffdaa346038eef1752e0b`, route fragment `1b467e3ebcc26b84a91f704a7dce8083b45e539ba10b451cb6a4b75a98602684`. List crop `(8, 8)` 100×30 dp, item height 28 dp. Nav crop `(8, 8)` 160×90 dp. Captions are not drawn. `itemColor(key)` is unchanged, so keys `p`, `q`, `r`, `s`, and `z` paint gray `#5c5c5c`.

## Pins

Same public Google Maven lock as `experiments/style-wrapper-round2/android-list-navigation/gradle.lockfile`. Lock SHA-256 `9eecff4869bd08aa1b0599d69cfe8a14b38b10a04bfa59573f044c640dcc38f6`, `equal` true.

| artifact | pin |
| --- | --- |
| `androidx.compose:compose-bom` | 2024.10.01, ui, foundation, animation, and ui-test 1.7.5 |
| `androidx.activity:activity-compose` | 1.9.3 |
| `androidx.navigation:navigation-compose` | 2.8.5 |
| `androidx.navigation:navigation-fragment` | 2.8.5 |
| `androidx.fragment:fragment-ktx` | 1.6.2 |
| `androidx.recyclerview:recyclerview` | 1.3.2 |
| `org.robolectric:robolectric` | 4.16.1 |
| `junit:junit` | 4.13.2 |

Coverage is only these pinned AndroidX artifacts, Robolectric 4.16.1, and the locked transitive versions.

## Inputs

Authored list, frozen before extract and lower: items Alpha, Beta, Gamma, Delta; keys a, b, c, d; insertion index 1, key e, caption Epsilon. Baseline View `plan.fields` copies those values and does not alias the authored arrays. `plan-keys` View fields keep the captions and replace the keys with p, q, r, s. View insertion is `plan.probe`: index 1, key z, caption Epsilon.

Authored navigation stays start inbox, destination archive, `arguments.from` inbox. `plan-destination` View fields are destination other, `arguments.from` spam. `paint-probe` sends both engines to other with `from` `paint-probe`. It is a marker measurement, not an independence arm. Compose rejects source `plan.fields`. View rejects source `authored`.

`pixelsAreIdentity` is false. `pixelsAreHistory` is false. Identity is `LazyListItemInfo.key` and `RecyclerView` stable item ids (`setHasStableIds(true)`, cache size 0, animator null). History is `NavController.currentBackStack` plus, on View, the `RouteFragment` arguments. The argument string is not drawn.

## list.items

Checks at 390 and 1440 are the same, all true: `composeReadsAuthored`, `viewReadsPlanFields`, `captionsConstant`, baseline first-on and last-off then scrolled to the last key, stable ids, `planKeysComposeUnmoved`, `planKeysViewMoved`. Repeat `deltaOver20` is 0 on whole and crop for both engines. `identity` is true.

Baseline stable ids, `idMatchesKey` true: a `34902897112120604`, b `34902897112120605`, c `34902897112120606`, d `34902897112120607`, e `34902897112120608`. Plan-keys View ids include p `34902897112120619` and z `34902897112120629`.

| phase | compose realized | view children | view scroll |
| --- | --- | --- | --- |
| before | a offset 0; b offset 28 | a top 0; b top 28 | 0 |
| scrolled | c offset -26; d offset 2 | c top -26; d top 2 | 82 |
| inserted | a offset 0; e offset 28 | a top 0; e top 28 | 0 |
| inserted, then scrolled | c offset -26; d offset 2 | c top -26; d top 2 | 110 |

`plan-keys` Compose stays on a, b and inserts e. `plan-keys` View shows p, q before scroll and inserts z under caption Epsilon. Against baseline, Compose before crop `deltaOver20` is 0 and `wholeShaEqual` is true. View before crop is 3000/3000 pixels, `maxDelta` 104, box `(0, 0)`–`(99, 29)`, `wholeShaEqual` false. Baseline Compose against View before crop `deltaOver20` is 0. `plan-keys` Compose against View is 3000/3000, `maxDelta` 104. Forty baseline crops match `android-list-navigation` evidence with `deltaOver0` 0.

## navigation.destination

Checks at both widths, all true: `composeReadsAuthored`, `viewReadsPlanFields`, `authoredReferenceFixed`, baseline push and pop on both engines, `planDestinationComposeUnmoved`, `planDestinationViewMoved`, repeat crop and whole `deltaOver20` 0, `composeRepeatStack`, `viewRepeatStack`. `history` is true.

| arm | engine | push stack | `from` on the fragment or route |
| --- | --- | --- | --- |
| baseline | compose and view | inbox, archive | inbox |
| plan-destination | compose | inbox, archive | inbox |
| plan-destination | view | inbox, other | spam |
| paint-probe | compose and view | inbox, other | paint-probe |

Center samples at crop `(80, 45)`, both engines: inbox `(146, 28, 54)`, archive `(22, 116, 92)`, other `(29, 78, 137)`. Pop returns to inbox. Compose plan-destination push matches baseline (`wholeShaEqual` true, crop `deltaOver20` 0). View plan-destination push crop differs in all 14400 pixels, `maxDelta` 233, box `(0, 0)`–`(159, 89)`.

## 224-pixel marker

Preserved. The symlinked `RouteCard` and `RouteFragment` were not reordered. Archive push, both widths: crop diff 224 pixels, `maxDelta` 233, box `(0, 0)`–`(19, 19)`. Whole-frame diff is the same 224 pixels at `(8, 8)`–`(27, 27)`. Compose white is 256 px at `(0, 0)` 16×16. View white is 256 px at `(4, 4)` 16×16. View layout bounds match that square: left 4, top 4, width 16, height 16, margins 4 and 4, gravity `8388659` (`TOP|START`), background `#ffffffff`, fragment 160×90.

Inbox initial: crop diff 512, `maxDelta` 227, box `(0, 0)`–`(19, 85)`. Compose white `(0, 0)` 16×16. View white `(4, 70)` 16×16, margins 4 and 70, same gravity. Other, the paint-probe push: crop and whole `deltaOver0` 0, and both crop SHA-256 values are `3d56a7a701f0312064a92d52d0dd72b08d849a8208caf13c8e3741bec94f5b25`. Both white squares sit at `(140, 70)` 16×16. View margins are right 4 and bottom 4, gravity `8388693` (`BOTTOM|END`).

Archive and inbox paint the white `Modifier.size(16.dp).background` before `offset`, so the Compose square stays at the origin while the View child is margin-offset. Other applies `offset` outside the mark, and both engines land on the same pixels. The 224-pixel archive mark is that 4 px shift in the corner, not a tuning target.
