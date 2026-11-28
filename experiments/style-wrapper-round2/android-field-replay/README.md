# Android field replay

Compose reads each declared operation's plan fields on its own. View reads the lowered `plan.fields` through `PlanFields` and records every top-level key it touches. The saved run is [evidence/results.json](evidence/results.json) (`status` `recorded`, 13 rows, `errors` `[]`).

Plates: [evidence/plate-drive-390.png](evidence/plate-drive-390.png), [evidence/plate-drive-1440.png](evidence/plate-drive-1440.png), [evidence/plate-pair-390.png](evidence/plate-pair-390.png), [evidence/plate-pair-1440.png](evidence/plate-pair-1440.png). Per-arm PNGs sit beside them. [evidence/plan.json](evidence/plan.json) is the plan that run consumed. [evidence/sha256sum.txt](evidence/sha256sum.txt) covers the 321 measurement files copied from the VM. [evidence/gradle-run-1.log](evidence/gradle-run-1.log.gz) and [evidence/gradle-run-2.log](evidence/gradle-run-2.log.gz) are the two Gradle logs.

## Run

Both toolkits consumed the same lowered fields in this run. The source and target use separate drawing code, but an extraction error shared by their input would pass a pixel comparison. These measurements establish backend behavior and field sensitivity. An independent-source trial must keep Compose fixed when only the View plan changes. The reproduction script expects an existing Android SDK.

Boat `bx_pykwty7s` (`dui-render-android-fields`), created 2026-11-28T19:01:46Z, type `default`, inbound `boat-only`, `url` null. This pass reused that running VM. It did not create, fork, or resume one. No port was published.

`host.txt` was written at 2026-11-28T19:30:20Z, the start of the second `run.sh`. Uname is `Linux box-node-84fa86e0c2e45d3a 6.8.0-117-generic`. JDK `21.0.13.1`. Gradle 8.12. Kotlin 2.0.21. `ANDROID_HOME=/home/user/android-sdk`. `emulator` was empty. `/dev/kvm` was present and unused. Node v24.22.1. The two plan tests passed before Gradle.

The first Gradle run, log sha256 `4c153cf382489756a9253be1019bc2507ed22a8ead40ea00f56cbb7d01b8b559`, exited 1 after 6m 36s. It recorded 13 rows and 6 assertion failures:

```
control.action twin@390 touch fired 0 while enabled=true
control.action twin@390 accessibility enabled bit false while enabled=true
control.action twin@1440 touch fired 0 while enabled=true
control.action twin@1440 accessibility enabled bit false while enabled=true
style.winner@390 compose unseen arm did not move pixels past the compose repeat
style.winner@1440 compose unseen arm did not move pixels past the compose repeat
```

The second run is the evidence directory. It was already in progress on this VM when this pass took the directory. `ps` showed no Java or Gradle process, and `/tmp/field-replay-run2.log` already contained `EXIT:0`. The log sha256 is `9360087198a279d88b4eb51ba5f922ab7d9abe505a1b32aa2806ca02bb3f063f`. `BUILD SUCCESSFUL in 5m 43s`. `FieldReplayTest > replay PASSED`. `field-replay status=recorded rows=13 errors=0`. No third test was started.

## Transfer

Evidence and the two logs were packed on the VM as gzip, 456117 bytes, sha256 `08b8ec9bc40ba56d93ee7c43a04043360e5ef37724a2244882e75271d969034b`. The archive was split into 23 raw chunks of at most 20000 bytes and pulled with `boat exec` base64. Every return had `stdoutTruncated` false. Each chunk's decoded length and sha256 matched the remote manifest, and the joined archive matched the remote sha256. After extract, all 321 paths in `sha256sum.txt` matched. All 318 PNGs start with the PNG signature. Local files were present before the VM was stopped. The stop was not forced (`stop_50f1040ca2e13920`). `boat info` then reported `state` `stopped`, `stoppedAt` `2026-11-28T19:42:46.743Z`, `stop.status` `completed`, `stop.forced` false, `stop.endedAt` `2026-11-28T19:42:46.785Z`, `stop.error` null. The newest snapshot completed at `2026-11-28T19:42:46.695Z` and `snapshotAvailable` is true. `boat ps` reported `live` false. The info object has no `running` field.

## Oracle

`results.json` `oracle.label`:

`org.robolectric:robolectric:unknown @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise ComposeView.draw onto the same native Canvas. View pixels are View.draw. Not an emulator framebuffer. HardwareRenderer.syncAndDraw is not called.`

`robolectricPackageVersion` is null. [build.gradle.kts](build.gradle.kts) declares `org.robolectric:robolectric:4.16.1`. Runtime SDK is 33. Java `21.0.13.1`. OS `Linux amd64 6.8.0-117-generic`.

Every Compose capture kind is `compose-view-draw-after-ComposeTimeoutException`. `captureToImage` did not return a bitmap. `nativeProbe.matchesDrawnColor` is true for red `[255, 0, 0, 255]` on `native-probe.png`.

Classpath: `material3TextField` true, `material3Button` true, `foundationGrid` false, `lazyVerticalGrid` true, `basicTextFieldOnClasspath` true. `basicTextFieldUsedAsReference` and `lazyVerticalGridUsedAsReference` are false.

Viewports are 390×844 (329160 pixels) and 1440×920 (1324800 pixels). A mismatch counts a channel delta above 20. Authored view repeat and authored Compose repeat are `deltaOver20` 0 on every row at both widths. The arm-to-arm `deltaOver20` counts below are the same at both widths. Sample coordinates match the plan's dp numbers (a spacing of 12 is a 12px gap; 50 percent of a 200px parent is a 100px child), so these two viewports are density-1 replicates. `withinComposeRepeat` is true when the Compose-versus-View `deltaOver20` is at most the Compose repeat, which is 0.

`usedByView` and `usedByCompose` in each row are the keys `PlanFields` marked on the last arm of that row (unseen, 1440). The unread check is `plan.fields` keys missing from `usedByView`. That list is empty on every row.

Excluded from the plan: `layout.overlay`, `list.items`, `navigation.destination`.

## Rows

Compose operation, View operation, and the keys the last arm marked. Twin and unseen each change one lowered field. `over20` is the full-frame channel-delta count against the authored bitmap. The same count was stored at 1440.

| row | Compose input | View operation | keys Compose marked | keys View marked | twin field, over20 view / compose | unseen field, over20 view / compose |
| --- | --- | --- | --- | --- | --- | --- |
| `flow.block` | `Column` | `vertical-layout` | `spacing`, `children` | `spacing`, `children` | `spacing` 0, 1440 / 1440 | `spacing` 28, 1920 / 1920 |
| `flow.inline` | `AnnotatedString` | `styled-text` | `runs`, `direction` | `runs`, `direction` | `runs` without icon, 196 / 192 | `runs` second icon, 156 / 144 |
| `layout.axis` | `Row` | `linear-layout` | `spacing`, `children`, `axis` | `axis`, `spacing`, `children` | `axis` vertical, 1152 / 1152 | `spacing` 28, 960 / 960 |
| `layout.grid` | `Grid` held | `grid-layout` | none | `tracks`, `items`, `spans` | `spans` span 1, 2916 / held | `spans` of `c`, 1944 / held |
| `text.run` | `Text` | `layout-text` | `font`, `direction`, `text`, `language` | `text`, `font`, `language`, `direction` | `text` `Wrap`, 805 / 805 | longer `text`, 1607 / 1607 |
| `image.fit` | `Image` | `scale-image` | `asset`, `intrinsicSize`, `fit` | `fit`, `asset`, `intrinsicSize` | `fit` `fit`, 207 / 207 | `fit` `fill`, 238 / 238 |
| `control.edit` | `TextField` | `editable-text` | `value`, `enabled` | `value`, `hint`, `enabled` | `value` empty, 259 / 305 | `value` `Bea`, 171 / 171 |
| `control.action` | `Button` | `button` | `label`, `action`, `enabled` | `label`, `enabled`, `action` | `enabled` true, 1276 / 2098 | `label` `Archive`, 160 / 119 |
| `scroll.axis` | `verticalScroll` | `scroll-container` | `offset`, `axis`, `content` | `axis`, `offset`, `content` | `offset` 0, 1488 / 1488 | `offset` 41, 372 / 372 |
| `style.winner` | `Modifier.chain` | `resolve-attributes` | `declarations`, `scope` | `declarations`, `scope` | order swap, view 0 / compose 2448 | background removed, 2640 / 2640 |
| `style.default` | `CompositionLocal` | `resolve-theme` | `property`, `policy`, `inheritedValue` | `property`, `policy`, `inheritedValue` | `policy` `provided`, 320 / 320 | `policy` `default`, 320 / 320 |
| `length.resolve` | `Dp` | `resolve-dimension` | `value`, `unit`, `reference` | `value`, `unit`, `reference` | `value` 10, 1280 / 1280 | `value` 80, 960 / 960 |
| `paint.order` | `Modifier.zIndex` | `order-by-z` | `children`, `depth` | `children`, `depth` | group depth 0, 440 / 440 | outer depth 6, 440 / 440 |

`flow.block`. Gaps are 12, 0, and 28 on both toolkits. Authored paired frames are within the repeat. Nonblank is 2800 on both.

`flow.inline`. Runs are painted in order. The icon token is an inline swatch. Dropping it moves both bitmaps. Adding a second icon moves both. Authored and unseen paired frames are outside the repeat (Compose height 24, View height 25). The twin with no icon matches (nonblank 185). Compose inline content and a View `ReplacementSpan` do not share placeholder metrics.

`layout.axis`. Horizontal places the icon to the right. Vertical places it below. Spacing 28 keeps the icon to the right and moves 960 pixels. Both toolkits agree on those booleans. Authored paired frames are outside the repeat (nonblank Compose 1818, View 1612) while the arm-to-arm counts match.

`layout.grid`. Compose hold, both widths: `held: pinned BOM 2024.10.01 foundation has no non-lazy Grid. The lazy grid composable is a different operation and is not drawn.` Compose nonblank is 0 and `composeDrives` is null. View still consumes `tracks`, `items`, and `spans`. Authored span cell is 108×18 at `(8, 8)`, then `b` and `c` at y 26. Twin span cell is 54×18 and `b` moves beside it. Unseen gives `c` a 108×18 cell. View repeat is 0.

`text.run`. Measure width stays 90. Text `Wrap boundary for glyph ink.` is 76px tall in Compose and 79px in View. `Wrap` is 19 and 22. The unseen sentence is 171 and 174. Paired frames are outside the repeat. Arm-to-arm counts match.

`image.fit`. Frame stays 48×32. Crop samples at the view center-left and top-left are white `(255, 255, 255)`, and the authored Compose samples match. `fit` center-left is red `(255, 0, 0)` and top-left is white. `fill` is red at both points. Paired frames are within the repeat (nonblank 100, 205, 278). The fit and fill `checks` objects recorded the view samples and omitted the Compose sample points.

`control.edit`. View text is `Ada`, empty, then `Bea`. Hint stays `Name` and enabled stays true. The saved Compose key list is `value` and `enabled` because the placeholder lambda is the only `hint` read and the stored list is the last arm, whose value is `Bea`. Both bitmaps move. Paired frames are outside the repeat: Compose nonblank stays 15998, View nonblank is 559, 639, and 567. Pixel equality is not a candidate. `material3.TextField` is the reference.

`scroll.axis`. `scrollY` is 24, 0, and 41. Offset 0 samples the head `#921c36` `(146, 28, 54)` in the port. Offsets 24 and 41 sample the tail `#16745c` `(22, 116, 92)`. Compose and View samples match. Paired frames are within the repeat. Nonblank is 1860.

`length.resolve`. Child widths are 100, 20, and 160. The witness stays 48×16 at `(8, 32)` on both toolkits. Paired frames are within the repeat.

`paint.order`. Overlap at `(55, 46)` is the inner green `#16745c` `(22, 116, 92)` when group depth is 2 and outer depth is 1. It is the outer red `#921c36` `(146, 28, 54)` when group depth is 0, and again when outer depth is 6. Compose and View samples match on the authored and unseen arms. Paired frames are within the repeat. Nonblank is 3560 on every arm. This capture's full frames stayed inside the zero repeat while the overlap color changed.

`style.default`. `provided-or-default`: the provided swatch is `#921c36` on both toolkits; the View sibling is `(250, 250, 250)` and the Compose sibling is the Compose default `#111111` `(17, 17, 17)`. `provided`: both swatches are `#921c36` on both toolkits, and the paired frames are within the repeat. `default`: View swatches are `(250, 250, 250)` (View nonblank 0) and Compose swatches are `#111111`. Policy moves each toolkit. The default colors stay the toolkit defaults.

## Button touch

`control.action` authored is `Save` disabled. Twin changes only `enabled` to true. Unseen changes only `label` to `Archive` and stays disabled. The same interaction counts were stored at 390 and 1440.

| arm | enabled | window touch | accessibility action | widget enabled | accessibility node enabled | Compose touch | Compose semantics disabled | performClick diagnostic fired |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| authored | false | 0 | 0 | false | false | 0 | true | true |
| twin | true | 1 | 1 | true | false | 1 | false | true |
| unseen | false | 0 | 0 | false | false | 0 | true | true |

The second run's oracle is the window touch and the accessibility click action. `performClick` returned true on the disabled button and the diagnostic listener fired. That call is recorded and is not the oracle. The accessibility node `isEnabled` bit stayed false on the enabled twin while the widget `isEnabled` bit was true and the accessibility action fired. The first run failed on that bit and on a touch count of 0. The second run's touch count on the enabled twin is 1.

## style.winner

Declarations are the only field that changes.

Authored order is background then padding. View edge `(10, 10)` and center `(38, 30)` are `#921c36`. Compose edge `(28, 28)` and center `(38, 30)` are the same red. Paired frames are within the repeat. Nonblank is 2640 on both.

Twin swaps the order to padding then background. View `deltaOver20` is 0 at both widths, and the View edge and center stay `#921c36`. Compose `deltaOver20` is 2448, max delta 227, nonblank 192. The order swap moves Compose and leaves the View bitmap unchanged. View `setBackground` and `setPadding` do not encode declaration order. That pair is not a View candidate. `toolkitOrder` stays unsupported.

Unseen keeps only padding. Both toolkits move 2640 pixels, max delta 227, and nonblank falls to 0. The View edge and center are white. Removing the background is a different paint from an order swap, and both toolkits move. The first run reported that this Compose arm did not move. The second run's Compose unseen `deltaOver20` is 2640.

## Reached and unsupported

Reached. Twelve Compose operations consumed their declared fields, and the unseen arm moved Compose pixels past the zero repeat at both widths. All thirteen View operations consumed every lowered field, and each unseen arm moved View pixels past the zero repeat. `layout.grid` is in that View set. The enabled button received a window touch and an accessibility click on the second run. Crop, fit, and fill separated on the 48×32 frame.

Unsupported or not a candidate.

- `layout.grid` has no Compose reference under Compose BOM `2024.10.01`. `LazyVerticalGrid` is on the classpath and was not drawn. View `GridLayout` still consumed `tracks`, `items`, and `spans`.
- `style.winner` View declaration order does not change pixels. Compose order does. The background-removed arm is a different control, and it moves both.
- `captureToImage` timed out on every arm. Pixels are `ComposeView.draw` on the software Canvas.
- No emulator framebuffer. `HardwareRenderer.syncAndDraw` was not called.
- `BasicTextField` is on the classpath and is not the edit reference.
- `performClick` fires on a disabled button. The accessibility node enabled bit stayed false on the enabled button.
- `flow.inline`, `layout.axis`, `text.run`, `control.edit`, and the `style.default` authored and default arms have paired frames outside the zero repeat. Their fields still move each toolkit.
- `layout.overlay`, `list.items`, and `navigation.destination` are not in this plan.
