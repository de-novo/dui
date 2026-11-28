# Android list items and navigation destinations

Isolated Gradle project for the two native rows the main Android run left unloaded: `list.items` and `navigation.destination`. It does not modify `experiments/style-wrapper-round2/android`.

Both Compose and View read keys, destinations and arguments from the lowered plan. This run measures real toolkit behavior with shared inputs. An independent authored reference is required to grade the registry mapping.

The recorded run is `evidence/results.json` (`status` `recorded`). `evidence/plan.json` is the registry plan that run consumed. Plates are `evidence/plate-list-390.png`, `evidence/plate-list-1440.png`, `evidence/plate-nav-390.png`, and `evidence/plate-nav-1440.png`. Per-phase crops sit beside them. The dependency lock is `gradle.lockfile`.

## Environment

Captured 2026-11-28T19:23:35Z through 19:23:54Z on Boat `bx_8n7e9nby` (`dui-render-web`). `evidence/host.txt` uname is `Linux box-node-3a686c52f524503b 6.8.0-117-generic`. JDK `21.0.13.1` Temurin at `/tmp/temurin21`. Gradle 8.12. `ANDROID_HOME=/home/user/android-sdk` with `platforms=android-34`. `GRADLE_USER_HOME=/tmp/android-list-navigation-gradle`. `emulator` was empty. `/dev/kvm` was present and unused. Node `v24.22.1` wrote the plan (`neutral=2 negative=2`). `gradle_exit=0`. JUnit `ListNavTest > listAndNavigation` passed. `BUILD SUCCESSFUL in 19s`.

`results.json` `oracle.label`:

`org.robolectric:robolectric:unknown @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise ComposeView.draw onto the same native Canvas. View pixels are View.draw. List identity is LazyListItemInfo.key and RecyclerView stable item ids. Navigation history is NavController.currentBackStack. Not an emulator framebuffer.`

`robolectricPackageVersion` is null. The dependency in `gradle.lockfile` is `org.robolectric:robolectric:4.16.1`. Runtime SDK is 33. Java `21.0.13.1`. OS `Linux amd64 6.8.0-117-generic`. Qualifiers include `mdpi`. Density on every viewport is 1.0. Viewports are 390×844 and 1440×920. The list and the routes are fixed dp, so the two widths are density replicates.

The first Compose capture kind is `compose-view-draw-after-ComposeTimeoutException`. Every later Compose capture is `compose-view-draw-after-prior-ComposeTimeoutException`: `captureToImage` did not return a bitmap, and the test did not wait on it again. View captures are `view-canvas-draw`. `HardwareRenderer.syncAndDraw` is not called.

Classpath probe, `jar` null on every class (Robolectric did not expose a `codeSource` URL):

| probe | loadable | class |
| --- | --- | --- |
| `recyclerView` | true | `androidx.recyclerview.widget.RecyclerView` |
| `navController` | true | `androidx.navigation.NavController` |
| `navHostFragment` | true | `androidx.navigation.fragment.NavHostFragment` |
| `composeNavigator` | true | `androidx.navigation.compose.ComposeNavigator` |

Both rows share one `setContent`. A session key swaps `LazyColumn` and `NavHost`. List scroll is `LazyListState.requestScrollToItem`. Realized keys are copied from `visibleItemsInfo` in `onGloballyPositioned`, after layout. The RecyclerView adapter sets `setHasStableIds(true)`, `setItemViewCacheSize(0)`, and `itemAnimator = null`.

## Pins

Public Google Maven, no credentials. Navigation is not in the Compose BOM, so it is pinned on the 2.8 line that still resolves Compose UI 1.7. RecyclerView stays on the 1.3 line that matches this compile SDK.

| artifact | pin |
| --- | --- |
| `androidx.compose:compose-bom` | 2024.10.01, which resolves ui, foundation, animation, and ui-test to 1.7.5 |
| `androidx.activity:activity-compose` | 1.9.3 |
| `androidx.navigation:navigation-compose` | 2.8.5 |
| `androidx.navigation:navigation-fragment` | 2.8.5 |
| `androidx.fragment:fragment-ktx` | 1.6.2 |
| `androidx.recyclerview:recyclerview` | 1.3.2 |
| `org.robolectric:robolectric` | 4.16.1 |
| `junit:junit` | 4.13.2 |

POMs named in `plan.json`:

- `https://dl.google.com/dl/android/maven2/androidx/compose/compose-bom/2024.10.01/compose-bom-2024.10.01.pom`
- `https://dl.google.com/dl/android/maven2/androidx/navigation/navigation-compose/2.8.5/navigation-compose-2.8.5.pom`
- `https://dl.google.com/dl/android/maven2/androidx/navigation/navigation-fragment/2.8.5/navigation-fragment-2.8.5.pom`
- `https://dl.google.com/dl/android/maven2/androidx/recyclerview/recyclerview/1.3.2/recyclerview-1.3.2.pom`

`gradle.lockfile` is the lock Gradle wrote with `--write-locks`. It contains those modules on `debugCompileClasspath`, `debugRuntimeClasspath`, `debugUnitTestCompileClasspath`, and `debugUnitTestRuntimeClasspath`. The project directory has no separate `buildscript-gradle.lockfile`.

Registry consumed by `plan.mjs`: `experiments/platform-style-rules/registry.mjs`. Compose source operations lower to view `adapter-items` and `navigate`.

## Consumed fields

Neutral `list.items` fields are `items` Alpha, Beta, Gamma, Delta and `keys` a, b, c, d. Assertion: key a is placed and key d is outside a 30px viewport. Negative twin phrase is `no items`. The negative plan is a second lowering with `items: []` and `keys: []`, assertion `empty alternate realizes no keys`.

An insertion probe `e` / Epsilon at index 1 is outside the consumed plan (`inConsumedPlan` false).

Neutral `navigation.destination` fields are `destination` `archive` and `arguments.from` `inbox`. Assertion: back stack visits archive and returns to inbox. Negative twin phrase is `no navigate call`. The negative plan is a second lowering, destination `other`, `arguments.from` `spam`, assertion `alternate destination is other, not archive`. It is a real navigation on a fresh `NavHost` and a fresh `NavHostFragment`, not a skipped call.

List crop is `(8, 8)` 100×30 dp. Each item is 28 dp tall, so a 30 dp viewport shows one full item and 2 px of the next. Nav crop is `(8, 8)` 160×90 dp. Route fills are inbox `#921c36`, archive `#16745c`, other `#1d4e89`. Item fills are a `#921c36`, b `#c4a574`, c `#16745c`, d `#1d4e89`, e `#e07a1f`. The argument string is not drawn. `argumentDrawn` is false.

## Losses

Recorded from the registry diagnostics and from the engines:

| row | platform | loss | what the run measured |
| --- | --- | --- | --- |
| `list.items` | compose | `viewport-realization` | Model keys are a, b, c, d. Before scroll, `visibleItemsInfo` holds a (index 0, offset 0, size 28) and b (index 1, offset 28, size 28). c and d are in the model and absent from the realized list. |
| `list.items` | view | `adapter-binding` | Before scroll, `getItemId` for d is `34902897112120607` while d is not a child. After `scrollBy`, d is a child at top 2. |
| `navigation.destination` | compose | `back-stack` | `currentBackStack` grows to archive and, after `popBackStack`, the archive entry is gone. |
| `navigation.destination` | view | `runtime-arguments` | The navigated controller entry and the `RouteFragment` arguments bundle both carry `from=inbox`. The crop does not. |

## list.items

Identity is `LazyListItemInfo.key` and `RecyclerView.Adapter.getItemId`. `pixelsAreIdentity` is false. The same phase table was recorded at 390 and at 1440. Compose and View realized the same keys at the same offsets. Repeat `deltaOver20` is 0 on both engines. `cropAcrossWidths` for the before crops is `deltaOver20` 0, `maxDelta` 0, for compose, for view, and for view against compose (3000 pixels).

Stable ids, `idMatchesKey` true, and unchanged across the insert:

| key | item id |
| --- | --- |
| a | 34902897112120604 |
| b | 34902897112120605 |
| c | 34902897112120606 |
| d | 34902897112120607 |
| e | 34902897112120608 |

| phase | compose realized | view children | view scroll offset |
| --- | --- | --- | --- |
| before | a index 0 offset 0; b index 1 offset 28 | a top 0; b top 28 | 0 |
| scrolled | c index 2 offset -26; d index 3 offset 2 | c top -26; d top 2 | 82 |
| inserted | a index 0 offset 0; e index 1 offset 28 | a top 0; e top 28 | 0 |
| inserted, then scrolled | c index 3 offset -26; d index 4 offset 2 | c top -26; d top 2 | 110 |
| negative | none | none, adapter length 0 | 0 |

Before-scroll nonblank is 3000. Negative nonblank is 0. Checks at both widths, all true: `composeFirstRealizedBefore`, `composeLastUnrealizedBefore`, `composeLastRealizedAfterScroll` (d realized and a absent), `composeLastKeySurvivesInsert` (d index 3 then 4), `composeNegativeEmpty`, `viewFirstVisibleBefore`, `viewLastNotVisibleBefore`, `viewLastIdKnownWhileOffscreen`, `viewLastVisibleAfterScroll`, `viewStableIdsUnchanged`, `viewLastPositionIncreases` (adapter position 3 then 4), `viewInsertedKey`, `viewNegativeEmpty`. `identity` is true at 390 and at 1440.

## navigation.destination

History is `NavController.currentBackStack` (route or label, plus arguments) and, on the view side, the fragment arguments bundle. `pixelsAreHistory` is false. The same destination list was recorded at 390 and at 1440. Repeat `deltaOver20` is 0 and `stackMatchesNavigated` is true on both engines. `cropAcrossWidths` for the navigated crops is `deltaOver20` 0 across 390 and 1440 for each engine (14400 pixels).

Compose entries have a route and a null label. Names are the route prefix (`archive/{from}` counts as archive). View entries have a label and a null route (`sh.dui.listnav:id/archive`, label `archive`). Both comparisons use that name.

| phase | destinations | `from` on the top entry |
| --- | --- | --- |
| initial | inbox | absent |
| navigated | inbox, archive | inbox |
| popped | inbox | absent, and archive is not in the stack |
| repeat | inbox, archive | inbox |
| alternate | inbox, other | spam |

View navigated fragment: `sh.dui.listnav.RouteFragment`, `viewLabel` archive, arguments `{from: inbox}`. Alternate fragment: `viewLabel` other, arguments `{from: spam}`. View controller arguments are only `from`. Compose controller arguments also include `android-support-nav:controller:deepLinkIntent`. The history check compares `from`.

Center samples, both engines, density 1: inbox `(146, 28, 54)`, archive `(22, 116, 92)`, other `(29, 78, 137)`.

The navigated compose and view crops differ by 224 pixels, `maxDelta` 233. Those pixels sit in the box `(0, 0)`–`(19, 19)` and are white `(255, 255, 255)` against archive `#16745c`, 112 each way: the 16 dp marks are shifted by 4 px, and the route fill at the center matches. A count of the saved 390 PNGs, not a field in `results.json`, shows the same kind of mark shift on the initial crops (512 pixels, box `(0, 0)`–`(19, 85)`) and an exact match on the alternate crops (0 pixels). That count is why the crops stay out of the history boolean.

Checks at both widths: compose and view initial `inbox`, navigated `archive`, argument `inbox`, popped `inbox`, repeat stack true, alternate `other`, alternate argument `spam`. `history` is true at 390 and at 1440.
