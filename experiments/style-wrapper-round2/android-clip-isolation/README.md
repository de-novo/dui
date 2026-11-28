# Android clip isolation

Measurement of why `clipChildren` on the owned container does not restore the child ink that Compose paints, and of two hosts that clip to the owner rectangle instead.

Recorded run: `evidence/results.json` (`status` `recorded`) and `evidence/isolate-toggles.json`. Plates are `evidence/plate-clip-390.png` and `evidence/plate-clip-1440.png`. Column order on each row is compose, default, blanket, ownership, viewport-host, draw-child, then the two candidate deltas against Compose. Red in a delta cell is a channel gap above 20. The rows are sorted by name: negative-origin, nested-mixed, positive.

## Oracle

Captured 2026-11-28T19:07:33Z on resumed Boat `bx_yvwx9hk6` (`dui-render-grid`), snapshot from the earlier Robolectric run on the same VM. `host.txt` uname is `Linux box-node-ea9eabfd90345d86 6.8.0-117-generic`. JDK `21.0.13.1`. Gradle 8.12. `ANDROID_HOME=/home/user/android-sdk`. `emulator` was empty. `/dev/kvm` was present and unused. Resume used `--no-env` and a 30 minute TTL. No public port was opened.

`results.json` `oracle.label` matches the prior software-canvas oracle. `robolectricPackageVersion` is null. The dependency in `build.gradle.kts` is `org.robolectric:robolectric:4.16.1`. SDK at runtime is 33. Java `21.0.13.1`. OS `Linux amd64 6.8.0-117-generic`.

Every Compose capture kind is `compose-view-draw-after-ComposeTimeoutException`. `captureToImage` did not return a bitmap. View captures are `view-canvas-draw`. `nativeProbe.matchesDrawnColor` is true for a red pixel `[255, 0, 0, 255]` on `android.graphics.Canvas` / `ARGB_8888`. `compositor.constructed` is true. `syncAndDraw` is `not called: HardwareRenderer needs a Surface, and no emulator framebuffer is available`. The recording canvas class is `android.graphics.RecordingCanvas`.

Classpath: `composeUi` true, `foundation` true, `canvasClipRect` true, `recyclerView` false, `navController` false, `material3Button` false. Those three artifacts were not added.

Density is 1.0 on every arm. Viewports are 390×844 and 1440×920. The fixtures are fixed dp, and the two widths repeated every count below. Compose repeat `deltaOver20` is 0. Each arm's own repeat `deltaOver20` is 0. `withinComposeRepeat` is true when the arm's `deltaOver20` against Compose is at most that repeat.

The frozen plan is the prior `clip-plan.json`, sha256 `4e031bd89e253ae426f6fbd4ed5dc75f1195f56b3a8947ba7b4d239ffa28b256`. `ClipIsolateTest` finished `BUILD SUCCESSFUL in 53s`. `ClipHostStudyTest` finished `BUILD SUCCESSFUL in 44s`.

## Isolate toggles

`ClipIsolateTest` ran first, before the candidate study. Geometry is the prior test: negative-origin stage `(28, 18)` 160×90 with a 36×20 child at `(-24, -16)`; nested ancestor `(10, 10)` 180×110, inner `(20, 16)` 100×60, same child offset. Ink is exact `#921c36` pixels. Nested `outside` counts that color outside the ancestor rectangle.

| tree | root clip | middle clip | inner clip | ink | outside ancestor |
| --- | --- | --- | --- | --- | --- |
| negative-origin | false | false |  | 720 |  |
| negative-origin | false | true |  | 720 |  |
| negative-origin | true | false |  | 48 |  |
| negative-origin | true | true |  | 48 |  |
| nested-mixed | false | false | false | 720 | 80 |
| nested-mixed | false | false | true | 720 | 80 |
| nested-mixed | false | true | false | 48 | 0 |
| nested-mixed | false | true | true | 48 | 0 |
| nested-mixed | true | false | false | 640 | 0 |
| nested-mixed | true | false | true | 640 | 0 |
| nested-mixed | true | true | false | 48 | 0 |
| nested-mixed | true | true | true | 48 | 0 |

`stageToggleChangesInkWhileRootClips` is false. With the root clipping, the stage flag leaves the 48-pixel ink, which is the original 672-pixel loss against 720. `mixInnerToggleChangesInkWhileRootAndAncestorClip` is false: the inner flag does not move the 48.

`clipChildren` on a parent clips that parent's child to the child's frame. On the negative-origin tree the outer root clips the stage to the stage frame, so the badge's overflow is already gone before the stage's own flag matters. Turning the stage flag on while the root is open still paints 720, because the badge is a plain view that already draws inside its own 36×20 frame. On the nested tree, an open root and a clipping ancestor paint 48: the ancestor clips the inner host to the inner frame, not to the ancestor rectangle. An open ancestor under a clipping root paints 640 with nothing outside the ancestor, which is the outer clip applied to the ancestor's own frame.

## Arms

View layout rectangles matched the frozen plan on every arm, both widths. Clip mode did not move layout. Child layout rects: positive `(52, 34)` 36×20; negative-origin `(4, 2)` 36×20; nested `(6, 10)` 36×20.

Compose `boundsInRoot` for the nested child is `(10, 10)` 32×20 at both widths. That is the clipped ink box, 32×20 = 640. The View `relativeTo` rect stays the unclipped layout box. The pixel delta between Compose and either candidate is 0, so this is a difference in the rectangle each side reports, not a difference in painted ink.

`inkLoss` is Compose child ink minus the arm's child ink when the arm paints fewer. `inkExtra` is the opposite. Nested region counts partition child-colored pixels.

| case | compose ink | default | blanket | ownership | viewport-host | draw-child |
| --- | --- | --- | --- | --- | --- | --- |
| positive | 720 | loss 0, ink 720, deltaOver20 0 | loss 0, ink 720, deltaOver20 0 | loss 0, ink 720, deltaOver20 0 | loss 0, ink 720, deltaOver20 0 | loss 0, ink 720, deltaOver20 0 |
| negative-origin | 720 | loss 672, ink 48, deltaOver20 672, max 227 | loss 0, ink 720, deltaOver20 0 | loss 672, ink 48, deltaOver20 672, max 227 | loss 0, ink 720, deltaOver20 0 | loss 0, ink 720, deltaOver20 0 |
| nested-mixed | 640 | loss 592, ink 48, deltaOver20 592, max 156, outside 0, band 0, inside inner 48 | loss 0, extra 80, ink 720, deltaOver20 80, max 227, outside 80, band 592, inside inner 48 | loss 592, ink 48, deltaOver20 592, max 156, outside 0, band 0, inside inner 48 | loss 0, ink 640, deltaOver20 0, outside 0, band 592, inside inner 48 | loss 0, ink 640, deltaOver20 0, outside 0, band 592, inside inner 48 |

Negative-origin region split for Compose, blanket, viewport-host, and draw-child: 48 inside the parent and 672 outside it. Default and ownership: 48 inside and 0 outside.

Nested band is child ink inside the ancestor and outside the inner. Compose and both candidates paint 592 there. Default and ownership paint 0 there. The inner overlap stays 48 on every arm, including default. The 48 that survives default is the child/inner intersection, not a full paint.

Samples, both widths:

- Negative-origin child center `(22, 12)` and outside-parent `(6, 12)`: Compose, blanket, viewport-host, and draw-child are `#921c36` `(146, 28, 54)`. Default and ownership are white `(255, 255, 255)`.
- Parent/child overlap `(28, 18)`: every arm is `#921c36`.
- Nested outside ancestor `(8, 20)`: Compose, default, ownership, and both candidates are white. Blanket is `#921c36`.
- Nested inside ancestor and outside inner `(16, 20)`, and child center `(24, 20)`: Compose, blanket, and both candidates are `#921c36`. Default and ownership are the ancestor `#c4b8a4` `(196, 184, 164)`.
- Inner/child overlap `(30, 26)`: every arm is `#921c36`.

Root `clipChildren` stays at the framework default `true`, and `rootClipAssigned` is false, on default, ownership, viewport-host, and draw-child. Blanket sets the root to false. The viewport host is the full viewport (`390×844` or `1440×920` at `(0, 0)`) with `clipChildren` false and `clipToPadding` false. Each owned layer is an `UnboundedChildHost` with `clipChildren` false. A `bounds` owner adds `canvas.save`, `clipRect(0, 0, width, height)`, and `restore`. viewport-host does that in `dispatchDraw`. draw-child does it in `drawChild`. A `visible` owner adds no rectangle.

Ownership on negative-origin still sets the owned parent `clipChildren` to false (`childClip` `visible`, `applied` true) and leaves the root clipping. Ink stays at 48. That is the same loss as default.

Opaque-unresolved is not a pixel candidate. Ownership leaves `clipChildren` true (`ownershipLeftFrameworkDefault` true). The candidate host records `explicitClip` `none` and does not assign the root flag. The host class itself sets `clipChildren` false, so that class is not a framework-default stand-in for an unresolved owner. No plate and no ink claim.

## Choice

`decision.selected` is `tie`. `matching` is `viewport-host` and `draw-child`. `rejected` is empty.

The mixed cases accept an arm only when layout stays on the frozen rects, the external root clip stays on, child ink equals Compose, the nested inside/outside counts equal Compose, and `deltaOver20` is within the Compose repeat. Both candidates do that at both widths, with `deltaOver20` 0 and `maxDelta` 0. Default fails negative-origin (loss 672) and nested-mixed (loss 592). Ownership fails the same two, with the owned flag set. Blanket matches negative-origin and positive, and fails nested-mixed by painting 80 child pixels outside the ancestor. It also turns the external root clip off, which these cases do not allow.

The two call sites are not distinguished by these fixtures. Each bounds owner has one child, so a clip around `dispatchDraw` and the same clip around `drawChild` cover the same drawing. Both call sites implement the same owner boundary in this corpus. Lost ink on default and ownership is unchanged by those arms and is not counted as success. The candidate match is a software-canvas measurement against Compose on these three boxes. It is not an emulator framebuffer and not a production-path change.

## Reproduce

From the checkout root on Linux, use the configured Android SDK and Gradle cache from the measured environment.

```sh
bash experiments/style-wrapper-round2/android-clip-isolation/run.sh
```

`run.sh` sets `JAVA_HOME` default `/usr/lib/jvm/java-21-openjdk-amd64` and `ANDROID_HOME` default `/home/user/android-sdk`, writes `evidence/host.txt`, runs `ClipIsolateTest`, then `ClipHostStudyTest`. JUnit records disagreements. A pixel gap does not fail the test. A harness exception does.
